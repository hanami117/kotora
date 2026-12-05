//! AniList's airing schedule: every episode that airs in a range of days, at its exact time. The
//! Airing page's days come from it, today's episodes that already aired included (AniList's
//! `nextAiringEpisode` moves to the next week as soon as an episode airs, so a timetable built on
//! it alone loses them), and so do earlier and later days.
//!
//! - **Public data:** no sign-in and no token, for MyAnimeList accounts too (by `idMal`), through
//!   the app's AniList budget ([`crate::anilist::Client::schedule`]).
//! - **Kept by UTC day** in the store's `kv` (`airing:day:<day number>`): a local day spans two
//!   UTC days, and one request covers every day missing at once. A day is asked for again after
//!   [`FRESH`] while it can still change, and after [`SETTLED_FRESH`] once it is well over.
//! - **No hoarding:** only the days the page shows are asked for, and [`prune`] forgets every day
//!   more than [`KEEP_BACK`] days back or [`KEEP_AHEAD`] ahead, and every copy older than
//!   [`MAX_AGE`].

use std::ops::Range;

use serde::{Deserialize, Serialize};

use crate::airing::SeasonAnime;
use crate::service::ServiceError;
use crate::store::Store;

const DAY: i64 = 86_400;
const KEY: &str = "airing:day:";
/// A day that can still change (today, the days ahead, yesterday) is asked for again after this.
pub const FRESH: i64 = 3 * 3600;
/// A day fetched a whole day after it ended is settled: asked for again only after this.
pub const SETTLED_FRESH: i64 = 14 * DAY;
/// Days kept before today and after it (UTC days), and the oldest copy kept.
pub const KEEP_BACK: i64 = 35;
pub const KEEP_AHEAD: i64 = 21;
pub const MAX_AGE: i64 = 30 * DAY;
/// Pages of 50 asked for at most in one refresh (a week has about 200 episodes).
pub const MAX_PAGES: u32 = 12;

/// One episode of the schedule.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Airs {
    /// AniList's media id.
    pub anilist: u32,
    /// Its MyAnimeList id, when AniList knows it.
    pub mal: Option<u32>,
    pub episode: u32,
    /// Unix seconds.
    pub at: i64,
    /// The show, with AniList's id.
    pub show: SeasonAnime,
}

impl Airs {
    /// The id on the active service: AniList's, or the MyAnimeList id (`None` when AniList has
    /// none: such a show can't be added to a MyAnimeList list, so the page leaves it out).
    pub fn id_for(&self, mal: bool) -> Option<u32> {
        if mal { self.mal } else { Some(self.anilist) }
    }

    /// The show with the active service's id.
    pub fn show_for(&self, mal: bool) -> Option<SeasonAnime> {
        Some(SeasonAnime { id: self.id_for(mal)?, ..self.show.clone() })
    }
}

/// A day as saved.
#[derive(Serialize, Deserialize)]
struct Saved {
    fetched_at: i64,
    items: Vec<Airs>,
}

fn key(day: i64) -> String {
    format!("{KEY}{day}")
}

/// The UTC days (day numbers) that `[from, to)` touches.
pub fn days(from: i64, to: i64) -> Range<i64> {
    from.div_euclid(DAY)..(to + DAY - 1).div_euclid(DAY)
}

/// Whether a copy of UTC day `day` fetched at `fetched_at` is still good at `now`. A fetch time in
/// the future (the clock was set back) is not.
pub fn is_fresh(day: i64, fetched_at: i64, now: i64) -> bool {
    let age = now - fetched_at;
    let settled = fetched_at >= (day + 2) * DAY;
    (0..if settled { SETTLED_FRESH } else { FRESH }).contains(&age)
}

/// What the store has for a range.
#[derive(Debug, Default, PartialEq)]
pub struct Loaded {
    /// The saved episodes in the range, soonest first.
    pub items: Vec<Airs>,
    /// The UTC days saved (even old copies): the page trusts the schedule on these.
    pub covered: Vec<i64>,
    /// The UTC days missing or past their time.
    pub stale: Vec<i64>,
}

/// The saved schedule of `[from, to)`.
pub fn load(store: &Store, from: i64, to: i64, now: i64) -> Loaded {
    let mut out = Loaded::default();
    for day in days(from, to) {
        match store.kv_get(&key(day)).ok().flatten().and_then(|v| serde_json::from_str::<Saved>(&v).ok()) {
            Some(s) => {
                if !is_fresh(day, s.fetched_at, now) {
                    out.stale.push(day);
                }
                out.covered.push(day);
                out.items.extend(s.items.into_iter().filter(|a| (from..to).contains(&a.at)));
            }
            None => out.stale.push(day),
        }
    }
    out.items.sort_by_key(|a| a.at);
    out
}

/// Saves `items` as the whole schedule of the UTC days `days` (a day with nothing is saved
/// empty, so it isn't asked for again).
pub fn save(store: &Store, items: &[Airs], days: Range<i64>, now: i64) {
    for day in days {
        let items: Vec<Airs> = items.iter().filter(|a| a.at.div_euclid(DAY) == day).cloned().collect();
        if let Ok(v) = serde_json::to_string(&Saved { fetched_at: now, items }) {
            let _ = store.kv_set(&key(day), &v);
        }
    }
}

/// Forgets the days far from today and the old copies.
pub fn prune(store: &Store, now: i64) {
    let today = now.div_euclid(DAY);
    for k in store.kv_keys(KEY).unwrap_or_default() {
        let Some(day) = k[KEY.len()..].parse::<i64>().ok() else {
            let _ = store.kv_del(&k);
            continue;
        };
        let old = || store.kv_get(&k).ok().flatten().and_then(|v| serde_json::from_str::<Saved>(&v).ok()).is_none_or(|s| now - s.fetched_at > MAX_AGE);
        if day < today - KEEP_BACK || day > today + KEEP_AHEAD || old() {
            let _ = store.kv_del(&k);
        }
    }
}

/// A source of schedule pages: `[from, to)` and a page number (from 0) give that page and
/// whether more follow. AniList in the app, a fake in tests.
pub type Source<'a> = &'a mut dyn FnMut(i64, i64, u32) -> Result<(Vec<Airs>, bool), ServiceError>;

/// Asks for the days of `[from, to)` that are missing or stale (all of them with `force`), in one
/// paged request over the span they cover, and saves them. Returns whether anything was asked.
/// With more pages than [`MAX_PAGES`], the last day reached is left out (it may be partial).
pub fn refresh(store: &Store, from: i64, to: i64, now: i64, force: bool, get: Source) -> Result<bool, ServiceError> {
    let wanted: Vec<i64> = if force { days(from, to).collect() } else { load(store, from, to, now).stale };
    let (Some(&first), Some(&last)) = (wanted.first(), wanted.last()) else {
        return Ok(false);
    };
    let (start, end) = (first * DAY, (last + 1) * DAY);
    let mut all: Vec<Airs> = Vec::new();
    let mut whole = end.div_euclid(DAY);
    for page in 0..MAX_PAGES {
        let (mut v, more) = get(start, end, page)?;
        all.append(&mut v);
        if !more {
            break;
        }
        if page + 1 == MAX_PAGES {
            whole = all.last().map_or(first, |a| a.at.div_euclid(DAY));
        }
    }
    save(store, &all, first..whole.max(first), now);
    prune(store, now);
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    const D: i64 = 20_000; // a UTC day number

    fn airs(id: u32, at: i64) -> Airs {
        Airs { anilist: id, mal: Some(id + 1000), episode: 3, at, show: SeasonAnime { id, title: format!("Show {id}"), ..Default::default() } }
    }

    #[test]
    fn the_days_of_a_range_are_every_utc_day_it_touches() {
        assert_eq!(days(D * DAY, (D + 1) * DAY), D..D + 1);
        assert_eq!(days(D * DAY - 3600, (D + 1) * DAY + 1), D - 1..D + 2);
        // A local week (UTC+9) spans 8 UTC days.
        let from = D * DAY - 9 * 3600;
        assert_eq!(days(from, from + 7 * DAY).count(), 8);
    }

    #[test]
    fn a_day_is_fresh_for_hours_until_it_is_well_over() {
        let now = (D + 1) * DAY;
        assert!(is_fresh(D, now - 3600, now));
        assert!(!is_fresh(D, now - FRESH, now), "today's copy is asked for again after three hours");
        assert!(!is_fresh(D, now + 60, now), "a fetch from the future is not trusted");
        let later = (D + 2) * DAY + 60;
        assert!(is_fresh(D, later, later + 10 * DAY), "a settled day stays good for two weeks");
        assert!(!is_fresh(D, later, later + SETTLED_FRESH));
    }

    #[test]
    fn saved_days_load_in_range_and_empty_days_count_as_saved() {
        let st = Store::open_memory().unwrap();
        let now = D * DAY + 100;
        let items = vec![airs(1, D * DAY + 10), airs(2, D * DAY + 20 * 3600), airs(3, (D + 1) * DAY + 5)];
        save(&st, &items, D..D + 3, now);
        let l = load(&st, D * DAY + 3600, (D + 2) * DAY, now);
        assert_eq!(l.items.iter().map(|a| a.anilist).collect::<Vec<_>>(), [2, 3], "only the range asked for");
        assert_eq!(l.covered, [D, D + 1]);
        assert!(l.stale.is_empty());
        let l = load(&st, (D + 2) * DAY, (D + 4) * DAY, now);
        assert_eq!((l.covered, l.stale), (vec![D + 2], vec![D + 3]), "an empty day is saved; a day never asked is not");
    }

    #[test]
    fn a_refresh_asks_once_for_the_span_of_missing_days() {
        let st = Store::open_memory().unwrap();
        let now = D * DAY;
        save(&st, &[], D + 1..D + 2, now);
        let mut asked = Vec::new();
        let mut get = |from: i64, to: i64, page: u32| {
            asked.push((from, to, page));
            Ok(if page == 0 { (vec![airs(1, D * DAY + 60)], true) } else { (vec![airs(2, (D + 2) * DAY + 60)], false) })
        };
        assert!(refresh(&st, D * DAY, (D + 3) * DAY, now, false, &mut get).unwrap());
        assert_eq!(asked, [(D * DAY, (D + 3) * DAY, 0), (D * DAY, (D + 3) * DAY, 1)]);
        let l = load(&st, D * DAY, (D + 3) * DAY, now);
        assert_eq!((l.items.len(), l.stale.len()), (2, 0));
        // Everything is fresh: nothing is asked.
        let mut none = |_: i64, _: i64, _: u32| -> Result<(Vec<Airs>, bool), ServiceError> { panic!("asked again") };
        assert!(!refresh(&st, D * DAY, (D + 3) * DAY, now + 60, false, &mut none).unwrap());
    }

    #[test]
    fn a_refresh_cut_by_the_page_cap_keeps_only_whole_days() {
        let st = Store::open_memory().unwrap();
        let now = D * DAY;
        let mut get = |_: i64, _: i64, page: u32| Ok((vec![airs(page, (D + i64::from(page) / 4) * DAY + i64::from(page))], true));
        refresh(&st, D * DAY, (D + 7) * DAY, now, false, &mut get).unwrap();
        let l = load(&st, D * DAY, (D + 7) * DAY, now);
        // Pages 0-11 reach day D+2; D+2 may be partial, so D and D+1 are saved.
        assert_eq!(l.covered, [D, D + 1]);
    }

    #[test]
    fn a_failed_request_saves_nothing() {
        let st = Store::open_memory().unwrap();
        let mut get = |_: i64, _: i64, _: u32| Err(ServiceError::Offline("no".into()));
        assert!(refresh(&st, D * DAY, (D + 1) * DAY, D * DAY, false, &mut get).is_err());
        assert!(load(&st, D * DAY, (D + 1) * DAY, D * DAY).covered.is_empty());
    }

    #[test]
    fn prune_forgets_far_days_and_old_copies() {
        let st = Store::open_memory().unwrap();
        let now = D * DAY;
        save(&st, &[], D - KEEP_BACK - 1..D - KEEP_BACK + 1, now);
        save(&st, &[], D + KEEP_AHEAD..D + KEEP_AHEAD + 2, now);
        save(&st, &[], D - 3..D - 2, now - MAX_AGE - 1);
        st.kv_set("airing:day:junk", "x").unwrap();
        st.kv_set("airing:dayx", "kept: another key").unwrap();
        prune(&st, now);
        let mut keys = st.kv_keys(KEY).unwrap();
        keys.sort();
        assert_eq!(keys, [key(D - KEEP_BACK), key(D + KEEP_AHEAD)]);
        assert!(st.kv_get("airing:dayx").unwrap().is_some());
    }

    #[test]
    fn a_myanimelist_account_sees_the_shows_by_their_myanimelist_id() {
        let a = airs(7, 0);
        assert_eq!(a.show_for(true).map(|s| s.id), Some(1007));
        assert_eq!(a.show_for(false).map(|s| s.id), Some(7));
        let b = Airs { mal: None, ..a };
        assert_eq!(b.show_for(true), None);
    }
}
