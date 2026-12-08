//! Absolute episode numbers: "Show - 22" when the list has "Show Part 2" (11 episodes) and Part 1
//! had 13. Some release groups number a show on across its cours or seasons; the services give
//! each one its own entry. When anime-relations ([`super::relations`]) has no rule for the show,
//! the franchise's chain of TV entries answers: AniList's PREQUEL and SEQUEL relations, with each
//! entry's episode count, summed from the first season (episode 22 is episode 9 of Part 2).
//!
//! - **Counted:** TV, TV_SHORT and ONA entries. Movies, OVAs, specials and recaps between two
//!   seasons are stepped through and not counted.
//! - **Unknown counts stop the count.** An airing entry without a count uses its next airing
//!   episode (a file of an episode up to that one can exist); anything else unknown leaves the
//!   match unsure.
//! - **Public data, kept small:** AniList's public API (no sign-in, for MyAnimeList accounts too
//!   by `idMal`), through the app's AniList budget. Asked only for an anime whose file has an
//!   episode past its count, one request per entry of the chain ([`MAX_FETCHES`] at most), kept
//!   in the store's `kv` ([`KEY`]) for [`FRESH_DONE`] (finished) or [`FRESH_AIRING`], forgotten
//!   after [`KEEP`]. A 429 holds every request off for its `Retry-After`, a failure for
//!   [`FAIL_HOLD`].

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::anilist::AirFail;
use crate::store::Store;

/// The `kv` key (public data, not the account's: sign out keeps it).
pub const KEY: &str = "recognize:chains";
/// A finished entry with a count is asked for again after this.
pub const FRESH_DONE: i64 = 30 * 86_400;
/// Any other entry (airing, not aired yet, no count) after this.
pub const FRESH_AIRING: i64 = 86_400;
/// An entry not asked for this long is forgotten.
pub const KEEP: i64 = 60 * 86_400;
/// After a failure, nothing is asked for this long.
pub const FAIL_HOLD: i64 = 10 * 60;
const MAX_HOLD: i64 = 6 * 3600;
/// Requests at most for one chain.
pub const MAX_FETCHES: usize = 10;
/// Counted entries walked at most each way.
const MAX_WALK: usize = 16;
/// Uncounted entries (movies, specials) stepped through in a row at most.
const MAX_THROUGH: usize = 3;

/// A prequel or sequel of an entry.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Edge {
    /// AniList's id.
    pub id: u32,
    /// AniList's format: `TV`, `TV_SHORT`, `ONA`, `MOVIE`, `OVA`, `SPECIAL`, …
    pub format: String,
}

/// One AniList anime and its place in the franchise.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Link {
    pub anilist: u32,
    pub mal: Option<u32>,
    pub title: String,
    pub format: String,
    pub episodes: Option<u32>,
    /// AniList's `RELEASING`.
    pub releasing: bool,
    /// The next episode to air, when airing.
    pub next_episode: Option<u32>,
    pub prequels: Vec<Edge>,
    pub sequels: Vec<Edge>,
    /// When it was fetched (unix seconds).
    pub at: i64,
}

/// Formats whose episodes count toward the absolute number.
pub fn counted(format: &str) -> bool {
    matches!(format, "TV" | "TV_SHORT" | "ONA")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Count {
    Known(u32),
    /// Airing, count unknown: episodes up to this one may have files.
    UpTo(u32),
    Unknown,
}

impl Link {
    fn count(&self) -> Count {
        match (self.episodes.filter(|n| *n > 0), self.next_episode.filter(|n| *n > 0)) {
            (Some(n), _) => Count::Known(n),
            (None, Some(next)) if self.releasing => Count::UpTo(next),
            _ => Count::Unknown,
        }
    }

    fn fresh(&self, now: i64) -> bool {
        let life = if !self.releasing && self.episodes.is_some() { FRESH_DONE } else { FRESH_AIRING };
        now - self.at < life && self.at <= now
    }

    /// Its id on the active service.
    fn id_for(&self, anilist: bool) -> Option<u32> {
        if anilist { Some(self.anilist) } else { self.mal }
    }
}

/// Where an absolute episode lands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Absolute {
    /// The destination's id on the active service.
    pub to: u32,
    pub to_title: String,
    /// The first season's title, to say the destination shortly ("Part 2").
    pub first_title: String,
    pub episode: u32,
    /// The file's own number.
    pub overall: u32,
    /// Every count on the way is known (or the destination airs and has that episode).
    pub sure: bool,
    /// Counted from the matched entry on (the file names a season), not from the first season.
    pub from_match: bool,
    /// The destination's count is unknown (said when unsure).
    pub count_unknown: bool,
}

/// What to ask AniList for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Query {
    AniList(u32),
    Mal(u32),
}

/// The kept chains, by AniList id.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Chains {
    links: BTreeMap<u32, Link>,
    /// No request before this (a 429's `Retry-After`, or a failure).
    hold_until: i64,
}

impl Chains {
    pub fn load(store: &Store) -> Chains {
        store.kv_get(KEY).ok().flatten().and_then(|v| serde_json::from_str(&v).ok()).unwrap_or_default()
    }

    fn save(&self, store: &Store) {
        let _ = store.kv_set(KEY, &serde_json::to_string(self).unwrap_or_default());
    }

    /// Adds entries (tests, and the fetch).
    pub fn insert(&mut self, link: Link) {
        self.links.insert(link.anilist, link);
    }

    pub fn len(&self) -> usize {
        self.links.len()
    }

    pub fn is_empty(&self) -> bool {
        self.links.is_empty()
    }

    fn by_service(&self, id: u32, anilist: bool) -> Option<&Link> {
        if anilist { self.links.get(&id) } else { self.links.values().find(|l| l.mal == Some(id)) }
    }

    /// The counted entries before (`forward` false, nearest first) or after the entry, and the
    /// AniList id of the first one on the way that isn't kept yet.
    fn walk(&self, start: &Link, forward: bool) -> (Vec<&Link>, Option<u32>) {
        let mut out: Vec<&Link> = Vec::new();
        let mut seen = vec![start.anilist];
        let mut cur = start;
        for _ in 0..MAX_WALK {
            match self.step(cur, forward, &mut seen, 0) {
                Ok(Some(next)) => {
                    out.push(next);
                    cur = next;
                }
                Ok(None) => break,
                Err(missing) => return (out, Some(missing)),
            }
        }
        (out, None)
    }

    /// The next counted entry after (or before) `from`: a counted relation first; else through
    /// a movie, an OVA or a special, each tried in turn (a recap leads nowhere, a movie may lead
    /// to the next season). `Err`: an entry on the way isn't kept yet.
    fn step<'a>(&'a self, from: &Link, forward: bool, seen: &mut Vec<u32>, depth: usize) -> Result<Option<&'a Link>, u32> {
        let edges = if forward { &from.sequels } else { &from.prequels };
        if let Some(e) = edges.iter().find(|e| counted(&e.format)) {
            if seen.contains(&e.id) {
                return Ok(None);
            }
            seen.push(e.id);
            return self.links.get(&e.id).map(Some).ok_or(e.id);
        }
        if depth >= MAX_THROUGH {
            return Ok(None);
        }
        let mut missing = None;
        for e in edges {
            if seen.contains(&e.id) {
                continue;
            }
            seen.push(e.id);
            match self.links.get(&e.id) {
                None => missing = missing.or(Some(e.id)),
                Some(l) => match self.step(l, forward, seen, depth + 1) {
                    Ok(Some(next)) => return Ok(Some(next)),
                    Ok(None) => {}
                    Err(m) => missing = missing.or(Some(m)),
                },
            }
        }
        missing.map_or(Ok(None), Err)
    }

    /// The next request to make for the chain of anime `id` (active service's ids): the entry
    /// itself, or one on its way that isn't kept or is old. `None`: all there and fresh.
    pub fn wanted(&self, id: u32, anilist: bool, now: i64, asked: &[Query]) -> Option<Query> {
        let me = if anilist { Query::AniList(id) } else { Query::Mal(id) };
        let Some(start) = self.by_service(id, anilist) else { return (!asked.contains(&me)).then_some(me) };
        let start_q = Query::AniList(start.anilist);
        if !start.fresh(now) && !asked.contains(&start_q) && !asked.contains(&me) {
            return Some(start_q);
        }
        if !counted(&start.format) {
            return None;
        }
        for forward in [false, true] {
            let (links, missing) = self.walk(start, forward);
            if let Some(q) = links.iter().filter(|l| !l.fresh(now)).map(|l| Query::AniList(l.anilist)).find(|q| !asked.contains(q)) {
                return Some(q);
            }
            if let Some(q) = missing.map(Query::AniList).filter(|q| !asked.contains(q)) {
                return Some(q);
            }
        }
        None
    }

    /// Where episode `ep` of anime `id` (active service's ids) lands when the file numbers on
    /// across the franchise's seasons. `None`: the episode is within the entry's count, or the
    /// chain can't say (not kept, a count unknown before it, past the chain's end).
    /// `from_match`: count from the matched entry on, not from the first season (the file names
    /// a season: "S2 - 15" numbers on from season 2's start, not the show's).
    pub fn absolute(&self, id: u32, ep: u32, anilist: bool, from_match: bool) -> Option<Absolute> {
        let start = self.by_service(id, anilist)?;
        if !counted(&start.format) {
            return None;
        }
        match start.count() {
            Count::Known(n) if ep <= n => return None,
            Count::UpTo(next) if ep <= next => return None,
            Count::Unknown => return None,
            _ => {}
        }
        let (back, missing_back) = self.walk(start, false);
        let (fwd, _) = self.walk(start, true);
        let chain: Vec<&Link> = back.iter().rev().copied().chain(std::iter::once(start)).chain(fwd).collect();
        let at = back.len();
        let make = |(i, episode, sure): (usize, u32, bool), from_match: bool| -> Option<Absolute> {
            let l = chain[i];
            Some(Absolute { to: l.id_for(anilist)?, to_title: l.title.clone(), first_title: chain[0].title.clone(), episode, overall: ep, sure, from_match, count_unknown: l.count() == Count::Unknown })
        };
        // From the first season: every entry before the match has a known count.
        // Landing on the matched entry with the same number is no move.
        if !from_match
            && missing_back.is_none()
            && back.iter().all(|l| matches!(l.count(), Count::Known(_)))
            && let Some(hit) = land(&chain, 0, ep).filter(|(i, e, _)| *i > at || (*i == at && *e != ep))
        {
            return make(hit, false);
        }
        // From the matched entry on: its count must be known to step past it.
        let Count::Known(_) = start.count() else { return None };
        land(&chain, at, ep).filter(|(i, _, _)| *i > at).and_then(|hit| make(hit, true))
    }
}

/// Counts `ep` episodes from `chain[from]` on: (index, its episode, sure).
fn land(chain: &[&Link], from: usize, ep: u32) -> Option<(usize, u32, bool)> {
    let mut rest = ep;
    for (i, l) in chain.iter().enumerate().skip(from) {
        match l.count() {
            Count::Known(n) if rest <= n => return Some((i, rest, true)),
            Count::Known(n) => rest -= n,
            // Airing: its next episode may have a file already.
            Count::UpTo(next) => return Some((i, rest, rest <= next)),
            Count::Unknown => return Some((i, rest, false)),
        }
    }
    None
}

/// One AniList answer for [`ensure`]: the entry, or `None` when AniList has no such anime.
pub type Fetched = Result<Option<Link>, AirFail>;

/// Fetches what the chain of anime `id` (active service's ids) misses, keeps it and returns true
/// when anything new came. Never asks while a hold runs. Runs on a worker (blocking requests).
pub fn ensure(store: &Store, chains: &mut Chains, id: u32, anilist: bool, now: i64, fetch: &mut dyn FnMut(Query) -> Fetched) -> bool {
    let before = chains.links.len();
    chains.links.retain(|_, l| now - l.at < KEEP);
    let mut changed = chains.links.len() != before;
    let mut asked = Vec::new();
    while asked.len() < MAX_FETCHES && now >= chains.hold_until {
        let Some(q) = chains.wanted(id, anilist, now, &asked) else { break };
        asked.push(q);
        match fetch(q) {
            Ok(Some(mut link)) => {
                link.at = now;
                chains.insert(link);
                changed = true;
            }
            Ok(None) => {}
            Err(AirFail::Wait(secs)) => {
                chains.hold_until = now + i64::try_from(secs).unwrap_or(MAX_HOLD).clamp(1, MAX_HOLD);
                changed = true;
                break;
            }
            Err(AirFail::Failed) => {
                chains.hold_until = now + FAIL_HOLD;
                changed = true;
                break;
            }
        }
    }
    if changed {
        chains.save(store);
    }
    changed
}

#[cfg(test)]
mod tests;
