//! Settings → General → Discord ("Show on Discord"): what Kotora shows as Discord's Rich Presence.
//!
//! Off by default, and then nothing exists: no thread, no socket, no work in `poll` beyond one
//! atomic read. Turned on, one worker thread (`kotora_core::discord`) talks to the Discord app on
//! this computer; Kotora makes no connection of its own. [`sync`] runs at the end of every
//! `poll` and of every worker message (`State::apply`: a window with no frames still follows the
//! player), builds the wanted status from Now Playing ([`Input`] → [`activity`], both pure) and
//! hands it to the worker only when it changed. Quitting clears it ([`shutdown`], then [`finish`]),
//! and so does a panic that ends Kotora (`crashlog.rs`).
//!
//! The status: Watching for an episode ("Kagurabachi", "Episode 7 of 24", the player's start and end
//! times while it plays), Playing for a chapter ("Blue Lock", "Chapter 362": Discord has no reading
//! type). Large image: the cover (a plain https URL the service serves; Discord's servers fetch
//! it), else Kotora's icon. One button to the entry on the user's service.

use std::sync::{Mutex, TryLockError};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use kotora_core::config::{Discord as Opts, StatusIn};
use kotora_core::discord::{self as dc, Activity, Worker};
use kotora_core::recognize::Found;
use kotora_core::service::ServiceId;

use crate::model::State;

/// What is playing or being read, before the options decide what to show.
#[derive(Clone, Debug, PartialEq)]
pub enum Input {
    Watching { title: String, episode: Option<u32>, total: Option<u32>, media_id: Option<u32>, cover: Option<String>, playing: bool, position: Option<f64>, duration: Option<f64>, rate: f64 },
    /// A comic being read (reading detection: YACReader or an open file), see [`current_reading`].
    Reading { title: String, chapter: Option<u32>, volume: Option<u32>, media_id: Option<u32>, cover: Option<String> },
}

/// The link to the Discord app's page for an entry on the user's service.
pub fn entry_url(service: ServiceId, manga: bool, id: u32) -> String {
    let kind = if manga { "manga" } else { "anime" };
    match service {
        ServiceId::Mal => format!("https://myanimelist.net/{kind}/{id}"),
        ServiceId::AniList => format!("https://anilist.co/{kind}/{id}"),
    }
}

fn button_label(service: ServiceId) -> &'static str {
    match service {
        ServiceId::Mal => "View on MyAnimeList",
        ServiceId::AniList => "View on AniList",
    }
}

/// Where a paused episode's stopped clock starts (2001-09-09, unix seconds): any time well in
/// the past works, Discord shows end - start.
const PAUSED_AT: i64 = 1_000_000_000;

/// The status for `input` under the options; `None` shows nothing. `now`: unix seconds.
pub fn activity(input: &Input, o: &Opts, service: ServiceId, now: i64) -> Option<Activity> {
    let icon = || (dc::ICON_ASSET.to_string(), "Kotora".to_string());
    let (kind, title, state, media_id, cover, manga, times) = match input {
        Input::Watching { title, episode, total, media_id, cover, playing, position, duration, rate } => {
            if !playing && o.hide_paused {
                return None;
            }
            let mut state = match (episode, total) {
                (Some(e), Some(t)) if *t > 0 => Some(format!("Episode {e} of {t}")),
                (Some(e), _) => Some(format!("Episode {e}")),
                _ => None,
            };
            if !playing {
                state = Some(match state {
                    Some(s) => format!("{s} \u{b7} Paused"),
                    None => "Paused".into(),
                });
            }
            // Times only while it plays: elapsed and remaining, as the player has them.
            // Paused: a clock that has already run out at the position (start and end both long
            // past, PAUSED_AT). With no times Discord counts from the status change instead, and it
            // has no paused state of its own; this shows "0:19 ━━ 0:19" and stays there. Fixed
            // times, not ones from `now`: the same pause is the same status, so nothing is resent.
            let paused_times = (!*playing).then_some(()).and_then(|_| {
                let pos = (position.filter(|p| *p >= 0.0)? as i64).max(1);
                Some((PAUSED_AT, Some(PAUSED_AT + pos)))
            });
            let times = paused_times.or_else(|| (*playing).then_some(()).and_then(|_| {
                let (pos, rate) = (position.filter(|p| *p >= 0.0)?, if *rate > 0.0 { *rate } else { 1.0 });
                let start = now - (pos / rate) as i64;
                let end = duration.filter(|d| *d > pos).map(|d| now + ((d - pos) / rate) as i64);
                Some((start, end))
            }));
            (3, title, state, *media_id, cover, false, times)
        }
        Input::Reading { title, chapter, volume, media_id, cover } => {
            let state = match (chapter, volume) {
                (Some(c), _) => Some(format!("Chapter {c}")),
                (None, Some(v)) => Some(format!("Volume {v}")),
                _ => None,
            };
            (0, title, state, *media_id, cover, true, None)
        }
    };
    let private = o.hide_title;
    let details = if private { if manga { "Reading manga".to_string() } else { "Watching anime".to_string() } } else { title.clone() };
    // Private: neither the title (hover text) nor the cover nor the link says what it is. The episode count stays.
    let cover = cover.as_deref().filter(|u| o.cover && !private && u.starts_with("https://") && u.len() <= 256);
    let (large, small) = match cover {
        Some(u) => (Some((u.to_string(), title.clone())), Some(icon())),
        None => (Some(icon()), None),
    };
    let button = media_id.filter(|_| o.buttons && !private).map(|id| (button_label(service).to_string(), entry_url(service, manga, id)));
    let (start, end) = match times {
        Some((s, e)) => (Some(s), e),
        None => (None, None),
    };
    // 0 the app's name, 1 the second line (the episode), 2 the first (the title).
    let status_display = match o.status() {
        StatusIn::App => 0,
        StatusIn::Title => 2,
        StatusIn::Episode => 1,
    };
    Some(Activity { kind, details, state, start, end, large, small, status_display, button })
}

/// What is playing, or else what is being read. The episode wins when both would show.
pub fn current(s: &State) -> Option<Input> {
    current_at(s, kotora_core::time::now_unix())
}

fn current_at(s: &State, now: i64) -> Option<Input> {
    current_watching(s).or_else(|| current_reading(s, now))
}

/// The comic open in a reader now, matched to a manga on the service. Closed (the viewer
/// quit, the file was closed): nothing, at once.
fn current_reading(s: &State, _now: i64) -> Option<Input> {
    let r = s.now_reading()?;
    if !s.manga.enabled {
        return None;
    }
    // A search's guess off the list is not shown (see `current_watching`).
    let media_id = match &r.found {
        Found::List { media_id, .. } => *media_id,
        Found::NotOnList { media_id, .. } if s.manga.entries.iter().any(|e| e.id == *media_id) => *media_id,
        _ => return None,
    };
    let title = s.reading_title(r);
    if title.is_empty() || (r.read.chapter.is_none() && r.read.volume.is_none()) {
        return None;
    }
    let cover = s.manga.entries.iter().find(|e| e.id == media_id).and_then(|e| e.cover_url.clone()).or_else(|| r.cover_url.clone());
    Some(Input::Reading { title, chapter: r.read.chapter, volume: r.read.volume, media_id: Some(media_id), cover })
}

/// What is playing, from the state: a file recognised as an anime on the list, or as one that
/// anime-relations or the franchise's chain moved a list entry's episode to (a sequel not added
/// yet). A search's guess off the list is not shown: it can be far off (a file named only by
/// its folder, "Downloads", was searched and showed as an anime called "Downloader").
fn current_watching(s: &State) -> Option<Input> {
    let n = s.now.as_ref().filter(|n| !n.gone)?;
    let on_list = |id: u32| s.entries.iter().any(|e| e.id == id);
    let media_id = match n.found {
        Found::List { media_id, .. } => media_id,
        Found::NotOnList { media_id, .. } if on_list(media_id) || n.relation.as_ref().is_some_and(|r| on_list(r.from_id)) => media_id,
        _ => return None,
    };
    let (_, title) = crate::ui::now_title(s, n);
    if title.is_empty() {
        return None;
    }
    let total = s.entries.iter().find(|e| e.id == media_id).and_then(|e| e.episodes);
    Some(Input::Watching {
        title,
        episode: n.episode(),
        total,
        media_id: Some(media_id),
        cover: crate::ui::now_cover_url(s, n).map(str::to_string),
        playing: n.playing,
        position: n.position_now(),
        duration: n.duration,
        rate: n.rate,
    })
}

// ----------------------------------------------------------------------------------- the worker

struct Link {
    worker: Worker,
    client_id: String,
    /// What the worker was last given (`None` for nothing; the outer `None`: not yet).
    last: Option<Option<Activity>>,
}

static LINK: Mutex<Option<Link>> = Mutex::new(None);
/// The one thing `poll` reads while the switch is off.
static ON: AtomicBool = AtomicBool::new(false);

/// How long a quit waits for Discord to take the status down.
const QUIT_WAIT: Duration = Duration::from_millis(400);
/// How long the end of the process waits for it: a status sent just before has to settle first.
const END_WAIT: Duration = dc::SETTLE.saturating_add(Duration::from_secs(1));

/// Whether the Application ID in use is still the placeholder: nothing is started then.
pub fn needs_client_id(o: &Opts) -> bool {
    dc::is_placeholder(&dc::client_id(&o.client_id))
}

/// Starts or stops the worker for the options. Never headless (no handle: the callers check).
pub fn apply(o: &Opts) {
    let id = dc::client_id(&o.client_id);
    let on = o.enabled && !dc::is_placeholder(&id);
    let mut link = LINK.lock().unwrap_or_else(|e| e.into_inner());
    if link.as_ref().is_some_and(|l| !on || l.client_id != id)
        && let Some(old) = link.take()
    {
        // Off the UI thread: the status comes down, then the thread ends.
        let _ = std::thread::Builder::new().name("kotora-discord-stop".into()).spawn(move || old.worker.stop(Duration::from_secs(3)));
    }
    if on && link.is_none() {
        *link = Some(Link { worker: Worker::start(id.clone(), dc::system_connector(), dc::Timing::default()), client_id: id, last: None });
    }
    // The next sync sends the status again (an option changed what it says).
    if let Some(l) = link.as_mut() {
        l.last = None;
    }
    ON.store(link.is_some(), Ordering::Relaxed);
}

/// Quit, on the UI thread: clears the status (a short wait) and ends the worker. One that still
/// lets a status settle is left for [`finish`].
pub fn shutdown() {
    ON.store(false, Ordering::Relaxed);
    let mut link = LINK.lock().unwrap_or_else(|e| e.into_inner());
    if link.as_ref().is_some_and(|l| l.worker.stop(QUIT_WAIT)) {
        *link = None;
    }
}

/// The process is about to end: after the event loop, with the window gone, or in a panic of the
/// main thread. The connection ends with it, and GoofCord then leaves a status sent just before
/// up for good (`dc::SETTLE`): wait until it is down. At once when nothing was shown in the last
/// seconds.
pub fn finish() {
    ON.store(false, Ordering::Relaxed);
    let mut link = match LINK.try_lock() {
        Ok(l) => l,
        Err(TryLockError::Poisoned(e)) => e.into_inner(),
        // The panic was in here, with the lock held: waiting for it would hang.
        Err(TryLockError::WouldBlock) => return,
    };
    if let Some(l) = link.take() {
        l.worker.stop(END_WAIT);
    }
}

/// At the end of `poll`: gives the worker the status when it changed. Off: one atomic read.
pub fn sync(s: &State) {
    if !ON.load(Ordering::Relaxed) {
        return;
    }
    let want = current(s).and_then(|i| activity(&i, &s.prefs.discord, s.service, kotora_core::time::now_unix()));
    let mut link = LINK.lock().unwrap_or_else(|e| e.into_inner());
    let Some(l) = link.as_mut() else { return };
    let same = match (&l.last, &want) {
        (Some(None), None) => true,
        (Some(Some(a)), Some(b)) => a.same_as(b, 3),
        _ => false,
    };
    // Nothing to clear before anything was shown.
    if same || (l.last.is_none() && want.is_none()) {
        l.last.get_or_insert(None);
        return;
    }
    l.worker.set(want.clone());
    l.last = Some(want);
}

impl State {
    /// An option of Settings → General → Discord changed.
    fn discord_changed(&mut self) {
        let o = self.prefs.discord.clone();
        if self.handle.is_some() {
            apply(&o);
            sync(self);
        }
    }

    pub fn set_discord(&mut self, on: bool) {
        self.prefs.discord.enabled = on;
        crate::detect::save_setting(self, "discord", "enabled", on.to_string());
        self.discord_changed();
    }

    pub fn set_discord_cover(&mut self, on: bool) {
        self.prefs.discord.cover = on;
        crate::detect::save_setting(self, "discord", "cover", on.to_string());
        self.discord_changed();
    }

    pub fn set_discord_buttons(&mut self, on: bool) {
        self.prefs.discord.buttons = on;
        crate::detect::save_setting(self, "discord", "buttons", on.to_string());
        self.discord_changed();
    }

    pub fn set_discord_hide_paused(&mut self, on: bool) {
        self.prefs.discord.hide_paused = on;
        crate::detect::save_setting(self, "discord", "hide_paused", on.to_string());
        self.discord_changed();
    }

    /// Show in status: applies at once (the status is sent again).
    pub fn set_discord_status(&mut self, v: StatusIn) {
        self.prefs.discord.status = v.key().into();
        crate::detect::save_setting(self, "discord", "status", kotora_core::config::quote(v.key()));
        self.discord_changed();
    }

    pub fn set_discord_hide_title(&mut self, on: bool) {
        self.prefs.discord.hide_title = on;
        crate::detect::save_setting(self, "discord", "hide_title", on.to_string());
        self.discord_changed();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn watching(playing: bool) -> Input {
        Input::Watching { title: "Kagurabachi".into(), episode: Some(7), total: Some(24), media_id: Some(61), cover: Some("https://cdn.myanimelist.net/images/anime/1/2.jpg".into()), playing, position: Some(300.0), duration: Some(1400.0), rate: 1.0 }
    }

    fn on() -> Opts {
        Opts { enabled: true, ..Opts::default() }
    }

    #[test]
    fn an_episode_playing() {
        let a = activity(&watching(true), &on(), ServiceId::AniList, 10_000).unwrap();
        assert_eq!((a.kind, a.details.as_str(), a.state.as_deref()), (3, "Kagurabachi", Some("Episode 7 of 24")));
        assert_eq!((a.start, a.end), (Some(9_700), Some(11_100)), "elapsed and remaining from the player");
        assert_eq!(a.large.as_ref().unwrap().0, "https://cdn.myanimelist.net/images/anime/1/2.jpg");
        assert_eq!(a.small.as_ref().unwrap().0, dc::ICON_ASSET);
        assert_eq!(a.button, Some(("View on AniList".into(), "https://anilist.co/anime/61".into())));
        let m = activity(&watching(true), &on(), ServiceId::Mal, 0).unwrap();
        assert_eq!(m.button.unwrap(), ("View on MyAnimeList".into(), "https://myanimelist.net/anime/61".into()));
    }

    #[test]
    fn speed_and_unknown_length() {
        let Input::Watching { .. } = watching(true) else { unreachable!() };
        let fast = match watching(true) {
            Input::Watching { title, episode, total, media_id, cover, playing, .. } => Input::Watching { title, episode, total, media_id, cover, playing, position: Some(300.0), duration: Some(1400.0), rate: 2.0 },
            r => r,
        };
        let a = activity(&fast, &on(), ServiceId::Mal, 10_000).unwrap();
        assert_eq!((a.start, a.end), (Some(9_850), Some(10_550)));
        let open = match watching(true) {
            Input::Watching { title, episode, media_id, cover, playing, .. } => Input::Watching { title, episode, total: None, media_id, cover, playing, position: Some(60.0), duration: None, rate: 1.0 },
            r => r,
        };
        let a = activity(&open, &on(), ServiceId::Mal, 1_000).unwrap();
        assert_eq!((a.start, a.end, a.state.as_deref()), (Some(940), None, Some("Episode 7")));
    }

    #[test]
    fn paused_shows_a_stopped_clock_or_hides() {
        let now = 1_800_000_000;
        let a = activity(&watching(false), &on(), ServiceId::Mal, now).unwrap();
        assert_eq!(a.state.as_deref(), Some("Episode 7 of 24 \u{b7} Paused"));
        let (s, e) = (a.start.unwrap(), a.end.unwrap());
        assert!(e < now && e > s, "a clock that has already stopped");
        let hide = Opts { hide_paused: true, ..on() };
        assert!(activity(&watching(false), &hide, ServiceId::Mal, 0).is_none());
        assert!(activity(&watching(true), &hide, ServiceId::Mal, 0).is_some());
    }

    /// The status for an episode with the player at `position` (seconds into a 1400 s file) at
    /// unix time `now`, as `sync` would build it from the latest report.
    fn at(now: i64, playing: bool, position: f64, rate: f64) -> Activity {
        let i = match watching(playing) {
            Input::Watching { title, episode, total, media_id, cover, playing, duration, .. } => Input::Watching { title, episode, total, media_id, cover, playing, position: Some(position), duration, rate },
            r => r,
        };
        activity(&i, &on(), ServiceId::AniList, now).unwrap()
    }

    /// Whether `sync` would send `b` after `a` (it skips what is the same within 3 s).
    fn sends(a: &Activity, b: &Activity) -> bool {
        !a.same_as(b, 3)
    }

    #[test]
    fn play_pause_resume_seek_and_speed_keep_the_clock_right() {
        // Plays from 300 s at t=10000.
        let play = at(10_000, true, 300.0, 1.0);
        assert_eq!((play.start, play.end), (Some(9_700), Some(11_100)));
        // The clock only moves with time: the same status a minute later is not sent again.
        let later = at(10_060, true, 360.0, 1.0);
        assert!(!sends(&play, &later), "nothing to send while it plays on");

        // Paused at 360 s (t=10060): a clock stopped at 360 s (both times past), a paused line.
        let paused = at(10_060, false, 360.0, 1.0);
        assert_eq!((paused.start, paused.end), (Some(PAUSED_AT), Some(PAUSED_AT + 360)), "Discord shows 6:00 / 6:00 and stops");
        assert_eq!(paused.state.as_deref(), Some("Episode 7 of 24 \u{b7} Paused"));
        assert_eq!(paused.details, "Kagurabachi", "title and episode stay");
        assert!(sends(&later, &paused));
        let j = paused.to_json();
        assert_eq!((j["timestamps"]["start"].as_i64(), j["timestamps"]["end"].as_i64()), (Some(PAUSED_AT), Some(PAUSED_AT + 360)), "{j}");
        // Minutes later, still paused: the same status, nothing is sent.
        assert!(!sends(&paused, &at(10_900, false, 360.0, 1.0)));

        // Resumed at t=10900 from 360 s: the clock is worked out from the position now, not
        // from before the pause.
        let resumed = at(10_900, true, 360.0, 1.0);
        assert_eq!((resumed.start, resumed.end), (Some(10_540), Some(11_940)));
        assert!(sends(&paused, &resumed));
        assert_eq!(resumed.state.as_deref(), Some("Episode 7 of 24"), "no Paused on a playing status");
        assert!(resumed.start.unwrap() > play.start.unwrap() + 800, "not the pre-pause clock");

        // A seek forward 10 min (t=10930, 390 s -> 990 s): the clock moves.
        let seeked = at(10_930, true, 990.0, 1.0);
        assert_eq!((seeked.start, seeked.end), (Some(9_940), Some(11_340)));
        assert!(sends(&resumed, &seeked));
        // A seek of a second or two is inside the tolerance (a playing file drifts that much).
        assert!(!sends(&resumed, &at(10_930, true, 391.0, 1.0)));
        // A seek back while paused moves the stopped clock to the new position.
        let paused_back = at(10_950, false, 12.0, 1.0);
        assert_eq!(paused_back.end, Some(PAUSED_AT + 12));
        assert!(sends(&paused, &paused_back));
        // ...and on resume the clock is from the new position.
        let back = at(10_960, true, 12.0, 1.0);
        assert_eq!((back.start, back.end), (Some(10_948), Some(12_348)));

        // The speed changes to 2x at 700 s (t=11000): the remaining time halves.
        let fast = at(11_000, true, 700.0, 2.0);
        assert_eq!((fast.start, fast.end), (Some(10_650), Some(11_350)));
        let slow = at(11_000, true, 700.0, 1.0);
        assert!(sends(&slow, &fast), "a rate change is a new status");
    }

    #[test]
    fn a_pause_never_leaves_a_running_timer() {
        // Paused with no position, no length: still no clock.
        let i = match watching(false) {
            Input::Watching { title, episode, total, media_id, cover, playing, .. } => Input::Watching { title, episode, total, media_id, cover, playing, position: None, duration: None, rate: 1.0 },
            r => r,
        };
        let a = activity(&i, &on(), ServiceId::Mal, 5).unwrap();
        assert!(a.start.is_none() && a.end.is_none());
        // Paused five seconds in: a clock stopped at 0:05, never one that runs.
        let p = at(1_800_000_000, false, 5.0, 1.0);
        assert!(p.end.unwrap() < 1_800_000_000 && p.end.unwrap() - p.start.unwrap() == 5);
        // "Hide while paused": the status is cleared (None), and comes back on resume.
        let hide = Opts { hide_paused: true, ..on() };
        assert!(activity(&watching(false), &hide, ServiceId::Mal, 0).is_none());
        assert!(activity(&watching(true), &hide, ServiceId::Mal, 0).unwrap().start.is_some());
    }

    #[test]
    fn privacy_and_options() {
        let p = activity(&watching(true), &Opts { hide_title: true, ..on() }, ServiceId::Mal, 0).unwrap();
        assert_eq!(p.details, "Watching anime");
        assert_eq!(p.large.as_ref().unwrap(), &(dc::ICON_ASSET.to_string(), "Kotora".to_string()), "no cover, no title in the hover text");
        assert!(p.small.is_none() && p.button.is_none());
        let json = p.to_json().to_string();
        assert!(!json.contains("Kagurabachi") && !json.contains("myanimelist") && !json.contains("61"), "{json}");
        let q = activity(&watching(true), &Opts { cover: false, buttons: false, ..on() }, ServiceId::Mal, 0).unwrap();
        assert_eq!(q.large.unwrap().0, dc::ICON_ASSET);
        assert!(q.button.is_none() && q.small.is_none());
        // A cover that isn't https, or is too long, is not sent.
        let odd = match watching(true) {
            Input::Watching { title, episode, total, media_id, playing, position, duration, rate, .. } => Input::Watching { title, episode, total, media_id, cover: Some("http://x/y.jpg".into()), playing, position, duration, rate },
            r => r,
        };
        assert_eq!(activity(&odd, &on(), ServiceId::Mal, 0).unwrap().large.unwrap().0, dc::ICON_ASSET);
    }

    #[test]
    fn show_in_status_maps_to_discords_display_type() {
        let t = |st: &str| activity(&watching(true), &Opts { status: st.into(), ..on() }, ServiceId::Mal, 0).unwrap().to_json()["status_display_type"].clone();
        assert_eq!(t("title"), 2);
        assert_eq!(t("episode"), 1);
        assert_eq!(t("app"), 0);
        assert_eq!(t("nonsense"), 2, "a bad value is the title");
        assert_eq!(Opts::default().status(), StatusIn::Title, "the default");
        // Paused keeps its second line, so Episode still works; a hidden title shows its stand-in.
        let a = activity(&watching(false), &Opts { status: "episode".into(), ..on() }, ServiceId::Mal, 0).unwrap();
        assert_eq!(a.status_display, 1);
        assert!(a.state.is_some());
        let r = Input::Reading { title: "Blue Lock".into(), chapter: None, volume: None, media_id: Some(1), cover: None };
        assert_eq!(activity(&r, &Opts { status: "episode".into(), ..on() }, ServiceId::Mal, 0).unwrap().to_json()["status_display_type"], 2, "no chapter: the title");
    }

    #[test]
    fn a_chapter() {
        let r = Input::Reading { title: "Blue Lock".into(), chapter: Some(362), volume: None, media_id: Some(99), cover: None };
        let a = activity(&r, &on(), ServiceId::AniList, 5).unwrap();
        assert_eq!((a.kind, a.details.as_str(), a.state.as_deref()), (0, "Blue Lock", Some("Chapter 362")));
        assert_eq!(a.button.unwrap().1, "https://anilist.co/manga/99");
        assert!(a.start.is_none());
        let p = activity(&r, &Opts { hide_title: true, ..on() }, ServiceId::Mal, 5).unwrap();
        assert_eq!(p.details, "Reading manga");
    }

    #[test]
    fn what_plays_comes_from_now_playing() {
        let s = State::fake();
        match current(&s) {
            Some(Input::Watching { title, .. }) => assert!(!title.is_empty()),
            other => assert!(s.now.is_none() || other.is_none(), "{other:?}"),
        }
        let mut s = State::fake();
        s.now = None;
        assert!(current(&s).is_none(), "nothing plays");
        if let Some(n) = State::fake().now {
            let mut s = State::fake();
            s.now = Some(crate::now::Now { gone: true, ..n });
            assert!(current(&s).is_none(), "a player that is gone shows nothing");
        }
    }

    /// A search's guess off the list never reaches Discord; the sequel of a list entry that
    /// anime-relations moved the episode to does, and so does an anime added to the list since.
    #[test]
    fn a_search_guess_off_the_list_is_not_shown() {
        let relation = |from_id| Some(crate::now::Relation { file_ep: 15, from_id, from_title: None, ep: 2, absolute: false });
        let mut s = State::fake();
        assert!(!s.entries.is_empty() && !s.entries.iter().any(|e| e.id >= 9000));
        let n = s.now.as_mut().unwrap();
        n.found = Found::NotOnList { media_id: 9001, title: "Velvet Comet".into() };
        assert!(current_watching(&s).is_none(), "found only by a search");
        s.now.as_mut().unwrap().relation = relation(9000);
        assert!(current_watching(&s).is_none(), "moved from an anime that isn't on the list either");
        s.now.as_mut().unwrap().relation = relation(s.entries[0].id);
        let Some(Input::Watching { title, media_id, .. }) = current_watching(&s) else { panic!("{:?}", current_watching(&s)) };
        assert_eq!((title.as_str(), media_id), ("Velvet Comet", Some(9001)));
        let mut s = State::fake();
        let id = s.entries[0].id;
        s.now.as_mut().unwrap().found = Found::NotOnList { media_id: id, title: "Velvet Comet".into() };
        assert!(current_watching(&s).is_some(), "on the list by now");
    }

    #[test]
    fn a_comic_found_only_by_a_search_is_not_shown() {
        let mut s = reading_state();
        s.reading.current.as_mut().unwrap().found = Found::NotOnList { media_id: 9002, title: "Glass Lantern Club".into() };
        assert!(current_at(&s, 1_100).is_none());
        s.reading.current.as_mut().unwrap().found = Found::NotOnList { media_id: 1, title: "Inkwell Cartographers".into() };
        assert!(matches!(current_at(&s, 1_100), Some(Input::Reading { media_id: Some(1), .. })), "on the list by now");
    }

    fn reading_state() -> State {
        let mut s = State::fake();
        crate::manga::fake(&mut s);
        s.now = None;
        crate::reading::fake(&mut s, "Inkwell Cartographers v12 c120.cbz", 14);
        s.reading.current.as_mut().unwrap().read.at = 1_000;
        s
    }

    #[test]
    fn a_comic_being_read_is_shown() {
        let s = reading_state();
        let Some(Input::Reading { title, chapter, volume, media_id, .. }) = current_at(&s, 1_100) else { panic!("{:?}", current_at(&s, 1_100)) };
        assert_eq!((title.as_str(), chapter, volume, media_id), ("Inkwell Cartographers", Some(120), Some(12), Some(1)));
        let a = activity(&current_at(&s, 1_100).unwrap(), &on(), ServiceId::Mal, 1_100).unwrap();
        assert_eq!((a.kind, a.details.as_str(), a.state.as_deref()), (0, "Inkwell Cartographers", Some("Chapter 120")));
        assert_eq!(a.button.unwrap().1, "https://myanimelist.net/manga/1");
    }

    #[test]
    fn reading_ends_when_the_comic_is_closed_or_cleared() {
        let mut s = reading_state();
        assert!(current_at(&s, 1_000 + 3 * 3600).is_some(), "open for hours: still read");
        // The reader closed it: the status goes at once (no timeout).
        s.reading_open(Vec::new());
        assert!(current_at(&s, 1_001).is_none(), "closed");
        let mut s = reading_state();
        s.manga.enabled = false;
        assert!(current_at(&s, 1_100).is_none(), "Manga mode off");
        s.manga.enabled = true;
        s.reading.current = None;
        assert!(current_at(&s, 1_100).is_none(), "the watch stopped or was reset");
        // A file that matches nothing shows nothing.
        crate::reading::fake(&mut s, "Nothing Known Anywhere c5.cbz", 14);
        s.reading.current.as_mut().unwrap().read.at = 1_000;
        assert!(current_at(&s, 1_100).is_none());
    }

    #[test]
    fn the_episode_wins_over_the_comic() {
        let mut s = reading_state();
        s.now = State::fake().now;
        match current_at(&s, 1_100) {
            Some(Input::Watching { .. }) => {}
            other => assert!(s.now.as_ref().is_none_or(|n| n.gone) || current_watching(&s).is_none(), "{other:?}"),
        }
        let w = current_watching(&s);
        if w.is_some() {
            assert!(matches!(current_at(&s, 1_100), Some(Input::Watching { .. })));
        }
    }

    #[test]
    fn off_means_nothing_runs() {
        // The default: no worker, and `sync` returns at the atomic read.
        assert!(!Opts::default().enabled);
        let s = State::fake();
        sync(&s);
        assert!(LINK.lock().unwrap().is_none());
        // The built-in id is a real Application ID, so a fresh install never asks for one.
        assert!(!needs_client_id(&on()));
        shutdown();
    }
}
