//! Detection glue: starts `kotora_detect` and one recognition thread, and hands their results to
//! the UI thread with `AppHandle::update_if`. Nothing here runs headless (no handle, no threads,
//! no config writes).
//!
//! The recognition thread blocks on its channel. For each new file it parses the name, reads the
//! saved list and the cache from the database, and (only when nothing on the list matches, the
//! user is signed in and not offline) asks MyAnimeList once, within the shared rate budget.
//! Then anime-relations may move the episode to another anime ("Season 2 - 15" is "Part 2",
//! episode 2). The rules are read once, at the first file; a newer copy is downloaded from GitHub
//! on a short thread at most once a week (not offline, `[recognition] relations_download`).
//! With no rule for an episode past the entry's count, the franchise's chain may place it
//! ("Show - 22" is Part 2, episode 9): fetched from AniList's public data on this thread when
//! needed (not offline), kept in the store (`recognize::chain`).

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};

use kotora_core::Media;
use kotora_core::config::{self, Config};
use kotora_core::paths;
use kotora_core::recognize::chain::{self, Chains as Chain};
use kotora_core::recognize::relations::{self, Relations};
use kotora_core::recognize::{self, Found, Parsed};
use kotora_core::store::Store;
use kotora_core::time::now_unix;
use kotora_detect::{Detector, Report, Settings, Switch};

use crate::model::{Handle, Msg, State};
use crate::now::{AltTitles, OffList, Prefs, Relation, Seen};


enum In {
    Report(Report),
    /// The user's pick for a title key (`None`: not an anime).
    Correct { key: String, media_id: Option<u32> },
    /// A newer anime-relations file was downloaded.
    Relations(Box<Relations>),
    /// The list gained or lost entries: the playing file is recognised again.
    ListChanged,
}

/// The running detection, kept in the state.
pub struct Glue {
    tx: Sender<In>,
    detector: Arc<Detector>,
}

impl Glue {
    /// For IINA (macOS) and mpv's pipe on Windows, which add a socket to the running detection.
    #[cfg(any(target_os = "macos", windows))]
    pub fn detector(&self) -> Arc<Detector> {
        self.detector.clone()
    }
}

/// The detection settings from `config.toml`.
pub fn settings(c: &Config) -> Settings {
    let d = Settings::default();
    Settings {
        threshold: f64::from(c.updates.threshold) / 100.0,
        off: Switch::ALL.into_iter().filter(|sw| !c.players.get(sw.config_key())).collect(),
        mpv_sockets: if c.players.mpv_sockets.is_empty() { d.mpv_sockets } else { c.players.mpv_sockets.iter().map(PathBuf::from).collect() },
        vlc_port: c.vlc.port,
        vlc_password: c.vlc.password.clone(),
        processes: c.players.process_scan,
        process_minutes: c.players.process_minutes.clamp(1, 180),
        mpc_port: c.mpc.port,
    }
}

/// At start (never headless): reads the settings and starts the sources.
pub fn start(s: &mut State) {
    let Some(h) = s.handle.clone() else { return };
    let c = Config::load(&paths::config_file()).unwrap_or_default();
    s.prefs = Prefs::from_config(&c);
    crate::clockfmt::start(s, h.clone());
    for w in c.warnings() {
        eprintln!("kotora: {w}");
    }
    // Home or the last page, in the switch's mode (`[startup]`).
    s.apply_startup(&c);
    // Off by default: nothing starts. On: one worker thread for the Discord app's local socket.
    crate::discord::apply(&s.prefs.discord);
    crate::settings::load(s, &c);
    crate::reading::load(s, &c);
    s.prefs.login = crate::autostart::read();
    s.worker.ask_on_higher.store(!c.updates.keep_higher_progress, std::sync::atomic::Ordering::Relaxed);
    #[cfg(not(windows))]
    crate::precise::check_conf(h.clone());
    let (tx, rx) = mpsc::channel::<In>();
    let rtx = tx.clone();
    let tx_for_refresh = tx.clone();
    let detector = kotora_detect::start(settings(&c), move |r| {
        let _ = rtx.send(In::Report(r));
    });
    let relations_download = c.recognition.relations_download;
    let detector = Arc::new(detector);
    // IINA's own settings may name a socket Kotora doesn't watch yet: add it to the running detection.
    #[cfg(target_os = "macos")]
    crate::iina::check(h.clone(), Some(detector.clone()));
    // Windows: which mpv.conf applies depends on the players that run; a pipe it names is watched.
    #[cfg(windows)]
    crate::precise::check_conf_win(h.clone(), detector.clone());
    let _ = std::thread::Builder::new().name("kotora-recognize".into()).spawn(move || run(&h, &rx, &tx_for_refresh, relations_download));
    s.glue = Some(Glue { tx, detector });
}

/// Remembers the user's pick (or "not an anime") for a title.
pub fn correct(s: &State, key: String, media_id: Option<u32>) {
    if let Some(g) = &s.glue {
        let _ = g.tx.send(In::Correct { key, media_id });
    }
}

/// The list gained or lost entries: recognise the playing file again (a match that left the list
/// is no list match any more; one that joined it is).
pub fn list_changed(s: &State) {
    if let Some(g) = &s.glue {
        let _ = g.tx.send(In::ListChanged);
    }
}

/// Writes one setting to `config.toml` and applies it to the sources, off the UI thread.
pub fn save_setting(s: &mut State, section: &'static str, key: &'static str, value: String) {
    let (Some(h), Some(g)) = (s.handle.clone(), s.glue.as_ref()) else { return };
    let detector = g.detector.clone();
    let _ = std::thread::Builder::new().name("kotora-settings".into()).spawn(move || {
        let path = paths::config_file();
        if let Err(e) = config::write_setting(&path, section, key, &value) {
            h.update_if(move |s, _| s.apply(Msg::QueueError(format!("Can't save the setting: {e}"))));
            return;
        }
        if let Ok(c) = Config::load(&path) {
            detector.set(settings(&c));
        }
    });
}

fn send(h: &Handle, msg: Msg) {
    h.update_if(move |s, _| s.apply(msg));
}

/// What recognition made of the current file.
struct Current {
    file: String,
    parsed: Option<Parsed>,
    found: Found,
    candidates: Vec<(u32, String)>,
    cover_url: Option<String>,
    /// The English and Japanese titles of a match that isn't on the list (its saved details).
    alt_titles: AltTitles,
    /// The episode in the file's name, before anime-relations moved it.
    file_episode: Option<u32>,
    /// anime-relations moved the file to an anime that isn't on the list: why.
    relation: Option<Relation>,
    off_list: OffList,
}

/// The rules: read at the first file (the newer of the downloaded and the built-in copy), and a
/// download started then when one is due.
fn rules<'a>(rel: &'a mut Option<Relations>, tx: &Sender<In>, download: bool) -> &'a mut Relations {
    let r = rel.get_or_insert_with(|| {
        let dir = paths::cache_dir();
        if download && !paths::offline_forced() && relations::due(&dir, now_unix().max(0) as u64) {
            let tx = tx.clone();
            let _ = std::thread::Builder::new().name("kotora-relations".into()).spawn(move || {
                if let Ok(Some(r)) = relations::refresh(&dir, now_unix().max(0) as u64, relations::fetch_github) {
                    let _ = tx.send(In::Relations(Box::new(r)));
                }
            });
        }
        relations::load(&paths::cache_dir())
    });
    // The ids of the active service.
    r.anilist = crate::account::active() == kotora_core::service::ServiceId::AniList;
    r
}

fn run(h: &Handle, rx: &Receiver<In>, tx: &Sender<In>, download: bool) {
    let mut store: Option<Store> = None;
    let mut current: Option<Current> = None;
    let mut rel: Option<Relations> = None;
    // The last report of the playing file, to send again after the list changed.
    let mut last = None;
    for msg in rx {
        match msg {
            In::Report(Report::Now(None)) => {
                current = None;
                last = None;
                send(h, Msg::Now(None));
            }
            In::Report(Report::Now(Some(track))) => {
                let file = track.playing.file().unwrap_or_default().to_string();
                if current.as_ref().is_none_or(|c| c.file != file) {
                    let r = rules(&mut rel, tx, download);
                    current = Some(recognise(&mut store, &file, r));
                }
                let Some(c) = &current else { continue };
                send(h, Msg::Now(Some(Box::new(seen(c, track.clone())))));
                last = Some(track);
            }
            In::ListChanged => {
                let (Some(c), Some(track)) = (&current, &last) else { continue };
                let fresh = recognise(&mut store, &c.file, rules(&mut rel, tx, download));
                send(h, Msg::Now(Some(Box::new(seen(&fresh, track.clone())))));
                current = Some(fresh);
            }
            In::Report(Report::Reached { key, file }) => send(h, Msg::Reached { key, file }),
            In::Report(Report::Sources(v)) => send(h, Msg::Players(v)),
            In::Relations(r) => rel = Some(*r),
            In::Correct { key, media_id } => {
                if let Some(st) = open(&mut store) {
                    let (id, source) = match media_id {
                        Some(id) => (id, "user"),
                        None => (0, "ignore"),
                    };
                    if let Err(e) = st.set_recognition(crate::account::name(), &key, id, source, "", now_unix()) {
                        send(h, Msg::QueueError(format!("Can't save your pick: {e}")));
                    }
                }
                if let Some(c) = &mut current
                    && c.parsed.as_ref().is_some_and(|p| p.key() == key)
                {
                    let found = match media_id {
                        Some(media_id) => Found::List { media_id, sure: true, why: "you picked it".into() },
                        None => Found::Ignored,
                    };
                    // The picked anime may move the file's episode (or not move it).
                    let items = open(&mut store).and_then(|st| st.load_list(crate::account::name()).ok()).unwrap_or_default();
                    if let Some(p) = &mut c.parsed {
                        p.episode = c.file_episode;
                        p.overall = None;
                        let r = rules(&mut rel, tx, download);
                        if let Some(st) = open(&mut store) {
                            r.chains = Chain::load(st);
                            if let Some(id) = recognize::chain_wanted(&found, c.file_episode, &items, r) {
                                fetch_chain(st, r, id);
                            }
                        }
                        c.found = recognize::redirect(found, p, &items, r);
                    }
                }
            }
        }
    }
}

fn seen(c: &Current, track: kotora_detect::Track) -> Seen {
    Seen { track, parsed: c.parsed.clone(), found: c.found.clone(), candidates: c.candidates.clone(), cover_url: c.cover_url.clone(), alt_titles: c.alt_titles.clone(), relation: c.relation.clone(), off_list: c.off_list.clone() }
}

fn open(store: &mut Option<Store>) -> Option<&mut Store> {
    if store.is_none() {
        *store = Store::open(&paths::db_file()).ok();
    }
    store.as_mut()
}

fn recognise(store: &mut Option<Store>, file: &str, rel: &mut Relations) -> Current {
    let nothing = |parsed: Option<Parsed>| Current {
        file: file.to_string(),
        file_episode: parsed.as_ref().and_then(|p| p.episode),
        parsed,
        found: Found::Nothing,
        candidates: Vec::new(),
        cover_url: None,
        alt_titles: AltTitles::default(),
        relation: None,
        off_list: OffList::default(),
    };
    let Some(mut parsed) = recognize::parse(file) else { return nothing(None) };
    let file_episode = parsed.episode;
    let Some(st) = open(store) else { return nothing(Some(parsed)) };
    let items = st.load_list(crate::account::name()).unwrap_or_default();
    // The kept chains (the library's worker may have added some).
    rel.chains = Chain::load(st);
    let key = parsed.key();
    let cached = st.recognition(crate::account::name(), &key).ok().flatten();
    let candidates = recognize::candidates(&parsed, &items).into_iter().take(8).map(|c| (c.media_id, c.title)).collect();
    // A pick `on_list` passed over (another season than the file's): the search may beat it.
    let pick = cached.as_ref().filter(|(id, src, _)| src == "user" && items.iter().any(|it| it.media.id == *id)).map(|(id, _, _)| *id);
    let mut found = match recognize::on_list(&parsed, &items, &cached, rel) {
        Some(f) => {
            if let Some(id) = recognize::season_answer(&parsed, &f, &cached, &items) {
                let title = items.iter().find(|it| it.media.id == id).map(|it| it.media.title.as_str()).unwrap_or_default();
                let _ = st.set_recognition(crate::account::name(), &key, id, recognize::FROM_SEASON, title, now_unix());
            }
            f
        }
        None => match cached_search(cached.clone(), &items) {
            Some(f) => f,
            None => search(st, &parsed, &items, &key, pick),
        },
    };
    // An episode past the entry's count that no rule moves: its franchise's chain may place it
    // (and make a list match sure). A search's answer is not asked again.
    if let Some(id) = recognize::chain_wanted(&found, file_episode, &items, rel)
        && fetch_chain(st, rel, id)
        && let Some(f) = recognize::on_list(&parsed, &items, &cached, rel)
    {
        found = f;
    }
    let before = found.clone();
    let found = recognize::redirect(found, &mut parsed, &items, rel);
    let relation = relation_reason(&before, &found, file_episode, parsed.episode, &items).map(|r| Relation { absolute: parsed.overall.is_some(), ..r });
    let mut c = Current { file: file.to_string(), parsed: None, found, candidates, cover_url: None, alt_titles: AltTitles::default(), file_episode, relation, off_list: OffList::default() };
    if let Found::NotOnList { media_id, .. } = c.found {
        let details = not_on_list_details(st, media_id);
        c.off_list.named = named(&parsed, &before, |id| match &details {
            Some(d) if d.id == id => Some(d.media()),
            _ => st.details(crate::account::name(), id).ok().flatten().map(|(d, _)| d.media()),
        });
        c.off_list.service = crate::account::active();
        if let Some(d) = details {
            c.off_list.media = Some(Box::new(d.media()));
            c.cover_url = d.cover_url;
            c.alt_titles = AltTitles { en: d.title_en, ja: d.title_ja };
        }
    }
    c.parsed = Some(parsed);
    c
}

/// Whether the file is named after what recognition found (`before`: before anime-relations moved
/// it, which it does by the episode, not by the name). `media`: an anime's saved details.
fn named(parsed: &Parsed, before: &Found, media: impl Fn(u32) -> Option<Media>) -> bool {
    match before {
        Found::List { sure, .. } => *sure,
        Found::NotOnList { media_id, title } => recognize::names(parsed, &media(*media_id).unwrap_or_else(|| Media { id: *media_id, title: title.clone(), ..Default::default() })),
        Found::Ignored | Found::Nothing => false,
    }
}

/// Fetches what the chain of list entry `id` misses (AniList's public data, the app's AniList
/// budget; not offline). True when anything new came.
fn fetch_chain(st: &Store, rel: &mut Relations, id: u32) -> bool {
    if paths::offline_forced() {
        return false;
    }
    let mut client = kotora_core::anilist::Client::new(kotora_core::mal::UreqTransport::default());
    let anilist = rel.anilist;
    chain::ensure(st, &mut rel.chains, id, anilist, now_unix(), &mut |q| client.chain_link(q))
}

/// Why the file is an anime that isn't on the list, when anime-relations moved it there (a list
/// match carries its reason in `why` already). The words are put together when shown
/// (`State::relation_text`), in the chosen title language: "episode 15 of Re:Zero 2nd Season is
/// episode 2 of Re:Zero 2nd Season Part 2 (anime-relations)".
fn relation_reason(before: &Found, after: &Found, file_ep: Option<u32>, ep: Option<u32>, items: &[kotora_core::ListItem]) -> Option<Relation> {
    let Found::NotOnList { media_id: to, .. } = after else { return None };
    let (from, from_title) = match before {
        Found::List { media_id, .. } => (*media_id, items.iter().find(|it| it.media.id == *media_id).map(|it| it.media.title.clone())),
        Found::NotOnList { media_id, title } => (*media_id, Some(title.clone())),
        _ => return None,
    };
    let (file_ep, ep) = (file_ep?, ep?);
    if from == *to && file_ep == ep {
        return None;
    }
    Some(Relation { file_ep, from_id: from, from_title, ep, absolute: false })
}

/// The details of an anime that isn't on the list (its cover, other titles and episode count):
/// the saved ones, else one details fetch (signed in and online), saved like the details page's,
/// so the next file asks nothing.
fn not_on_list_details(st: &Store, id: u32) -> Option<kotora_core::service::Details> {
    if let Some((d, _)) = st.details(crate::account::name(), id).ok().flatten() {
        return Some(d);
    }
    let d = crate::account::open()?.details(id).ok()?;
    let _ = st.save_details(crate::account::name(), &d, now_unix());
    Some(d)
}

/// A search answer from the cache (30 days: no second call), or what another file of the season
/// was, checked against the list as it is now. `None`: neither, or one that left the list with no
/// title saved (search again).
fn cached_search(cached: kotora_core::recognize::Cached, items: &[kotora_core::ListItem]) -> Option<Found> {
    let (id, source, title) = cached.filter(|(_, src, _)| src == "search" || src == recognize::FROM_SEASON)?;
    Some(match id {
        0 => Found::Nothing,
        id if items.iter().any(|it| it.media.id == id) => {
            let why = if source == "search" { format!("found by a {} search", crate::account::active().title()) } else { "another file of this season was this anime".into() };
            Found::List { media_id: id, sure: false, why }
        }
        _ if title.is_empty() => return None,
        id => Found::NotOnList { media_id: id, title },
    })
}

/// The search (signed in and online only): one, or two when the first names no anime of the
/// file's season and the file has more to go by ([`recognize::second_search`]). The answer is
/// cached either way, except a pick that still stands: it stays the cached answer. `pick`: the
/// user's pick of another season (unsure when the search can't run).
fn search(st: &Store, parsed: &Parsed, items: &[kotora_core::ListItem], key: &str, pick: Option<u32>) -> Found {
    let unsure_pick = || match pick {
        Some(id) => Found::List { media_id: id, sure: false, why: format!("you picked it, but the file says season {}", recognize::file_season(parsed).unwrap_or(1)) },
        None => Found::Nothing,
    };
    if paths::offline_forced() || items.is_empty() {
        return unsure_pick();
    }
    let Some(mut svc) = crate::account::open() else { return unsure_pick() };
    let Ok(mut hits) = svc.search(&parsed.title) else { return unsure_pick() };
    let mut complete = true;
    if let Some(q) = recognize::second_search(parsed, &hits) {
        match svc.search(q) {
            Ok(more) => hits.extend(recognize::second_hits(parsed, more)),
            Err(_) => complete = false,
        }
    }
    let found = recognize::from_search_picked(parsed, &hits, items, pick);
    // An answer the second search might have bettered is not kept: the next look asks again.
    if !complete || matches!(found, Found::List { media_id, sure: true, .. } if Some(media_id) == pick) {
        return found;
    }
    // The title is kept for a hit on the list too: it may leave the list.
    let (mid, title) = match &found {
        Found::List { media_id, .. } => (*media_id, hits.iter().find(|h| h.id == *media_id).map(|h| h.title.clone()).unwrap_or_default()),
        Found::NotOnList { media_id, title } => (*media_id, title.clone()),
        _ => (0, String::new()),
    };
    let _ = st.set_recognition(crate::account::name(), key, mid, "search", &title, now_unix());
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_follow_the_config() {
        let c = Config::parse("[updates]\nthreshold = 90\n[players]\nvlc = false\nmpv_sockets = [\"/tmp/x.sock\"]\n[vlc]\nport = 9090\npassword = \"p\"\n").unwrap();
        let s = settings(&c);
        assert!((s.threshold - 0.9).abs() < 1e-9);
        assert_eq!(s.off, vec![Switch::Vlc]);
        assert_eq!(s.mpv_sockets, vec![PathBuf::from("/tmp/x.sock")]);
        assert_eq!((s.vlc_port, s.vlc_password.as_str()), (9090, "p"));
        assert_eq!(settings(&Config::default()).mpv_sockets, Settings::default().mpv_sockets);
        assert!(s.processes && s.process_minutes == 15);
        let c = Config::parse("[players]\nprocess_scan = false\nprocess_minutes = 0\n").unwrap();
        assert_eq!((settings(&c).processes, settings(&c).process_minutes), (false, 1));
    }

    /// A search answer cached while its hit was on the list: removed since, it is "not on your
    /// list" with its title, or searched again when an older row kept no title.
    #[test]
    fn a_cached_search_hit_follows_the_list() {
        let media = kotora_core::Media { id: 7, title: "Lanterns of Kirigaoka".into(), ..Default::default() };
        let it = kotora_core::ListItem { media, status: kotora_core::Status::Watching, progress: 1, score: None, rewatching: false, times_rewatched: 0, volumes: 0, updated_at: 0 };
        let row = |id: u32, title: &str| Some((id, "search".to_string(), title.to_string()));
        assert!(matches!(cached_search(row(7, "Lanterns of Kirigaoka"), std::slice::from_ref(&it)), Some(Found::List { media_id: 7, sure: false, .. })));
        assert_eq!(cached_search(row(7, "Lanterns of Kirigaoka"), &[]), Some(Found::NotOnList { media_id: 7, title: "Lanterns of Kirigaoka".into() }));
        assert_eq!(cached_search(row(7, ""), &[]), None, "search again");
        assert_eq!(cached_search(row(0, ""), &[]), Some(Found::Nothing));
        assert_eq!(cached_search(Some((7, "user".into(), String::new())), &[]), None);
        // What another file of the season was: the same, and it says so.
        let season = Some((7, recognize::FROM_SEASON.to_string(), "Lanterns of Kirigaoka".to_string()));
        assert_eq!(cached_search(season.clone(), std::slice::from_ref(&it)), Some(Found::List { media_id: 7, sure: false, why: "another file of this season was this anime".into() }));
        assert!(matches!(cached_search(season, &[]), Some(Found::NotOnList { media_id: 7, .. })));
    }

    /// Asked about only when the file is named after the match; a rule that moved it on goes by
    /// the match before.
    #[test]
    fn a_file_is_named_after_its_match_or_not() {
        let film = recognize::parse("/v/Paper Crane Detective (2003).mkv").unwrap();
        let hit = |title: &str| Found::NotOnList { media_id: 7, title: title.into() };
        assert!(named(&film, &hit("Paper Crane Detective"), |_| None), "no details: by the found title");
        assert!(!named(&film, &hit("Kami Tsuru no Tantei"), |_| None));
        let details = |id| (id == 7).then(|| Media { id, title: "Kami Tsuru no Tantei".into(), title_en: Some("Paper Crane Detective".into()), ..Default::default() });
        assert!(named(&film, &hit("Kami Tsuru no Tantei"), details), "by its English title");
        let on = |sure| Found::List { media_id: 1, sure, why: String::new() };
        assert!(named(&film, &on(true), |_| None) && !named(&film, &on(false), |_| None));
        assert!(!named(&film, &Found::Nothing, |_| None));
    }

    #[test]
    fn a_redirect_off_the_list_says_why() {
        let list = Found::List { media_id: 31240, sure: true, why: "same title in your list".into() };
        let off = Found::NotOnList { media_id: 42203, title: "Re:Zero 2nd Season Part 2".into() };
        let why = relation_reason(&list, &off, Some(15), Some(2), &[]).unwrap();
        assert_eq!(why, Relation { file_ep: 15, from_id: 31240, from_title: None, ep: 2, absolute: false });
        // Found by a search and not moved: no reason line.
        assert_eq!(relation_reason(&off, &off, Some(2), Some(2), &[]), None);
        assert_eq!(relation_reason(&list, &list, Some(15), Some(2), &[]), None, "a list match says it in `why`");
    }
}
