//! Recorded, made-up AniList answers (`fixtures/`): no test calls AniList.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use super::*;
use crate::score::ten;

mod manga;

/// A made-up JWT whose `exp` is 1800000000 (its signature is not real).
const JWT: &str = "eyJ0eXAiOiAiSldUIiwgImFsZyI6ICJSUzI1NiJ9.eyJhdWQiOiAiOTk5OTkiLCAianRpIjogIm1hZGUtdXAiLCAiaWF0IjogMTcwMDAwMDAwMCwgImV4cCI6IDE4MDAwMDAwMDAsICJzdWIiOiAiNDI0MjQyIiwgInNjb3BlcyI6IFtdfQ.bWFkZS11cC1zaWduYXR1cmUtbm90LXJlYWw";

const VIEWER_JSON: &str = include_str!("fixtures/viewer.json");
const LIST1: &str = include_str!("fixtures/list-chunk1.json");
const LIST2: &str = include_str!("fixtures/list-chunk2.json");
const DETAILS: &str = include_str!("fixtures/details.json");
const SEASON: &str = include_str!("fixtures/season.json");
const SEARCH: &str = include_str!("fixtures/search.json");
#[cfg(feature = "desktop")]
const SCHEDULE: &str = include_str!("fixtures/schedule.json");

/// What a test transport saw: URL, bearer, JSON body.
type Seen = Arc<Mutex<Vec<(String, Option<String>, Value)>>>;

/// Answers from a script, in order, and records each request.
struct Script {
    answers: RefCell<VecDeque<Result<Response, String>>>,
    seen: Seen,
}

impl Transport for Script {
    fn send(&self, req: &Request) -> Result<Response, String> {
        let body = req.json.as_deref().map(|j| serde_json::from_str(j).unwrap()).unwrap_or(Value::Null);
        self.seen.lock().unwrap().push((req.url.clone(), req.bearer.clone(), body));
        self.answers.borrow_mut().pop_front().expect("an answer for each request")
    }
}

fn ok(body: &str) -> Result<Response, String> {
    Ok(Response { status: 200, retry_after: None, body: body.to_string() })
}

fn status(code: u16, body: &str) -> Result<Response, String> {
    Ok(Response { status: code, retry_after: None, body: body.to_string() })
}

fn client(answers: Vec<Result<Response, String>>) -> (Client<Script>, Seen, Arc<Mutex<Vec<Duration>>>) {
    let seen: Seen = Arc::default();
    let waits: Arc<Mutex<Vec<Duration>>> = Arc::default();
    let w = waits.clone();
    let c = Client::new(Script { answers: RefCell::new(answers.into()), seen: seen.clone() }).with_own_budget().with_sleep(move |d| w.lock().unwrap().push(d));
    (c, seen, waits)
}

fn data(body: &str) -> Value {
    serde_json::from_str::<Value>(body).unwrap()["data"].clone()
}

/// A token file in a temp dir with a token good until 1800000000 (or `expires_at`).
fn token_dir(tag: &str, expires_at: Option<i64>) -> (std::path::PathBuf, TokenStore) {
    let dir = std::env::temp_dir().join(format!("kotora-al-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let store = TokenStore::new(dir.join("tokens.json"));
    if let Some(at) = expires_at {
        store.save_anilist(&Token { access_token: JWT.into(), refresh_token: String::new(), expires_at: at }).unwrap();
    }
    (dir, store)
}

#[test]
fn the_sign_in_page_asks_for_a_token_and_no_secret() {
    let url = authorize_url("12345");
    assert_eq!(url, "https://anilist.co/api/v2/oauth/authorize?client_id=12345&response_type=token");
    assert!(!url.contains("secret"));
}

#[test]
fn tokens_come_pasted_bare_or_in_the_redirect() {
    let now = 1_700_000_000;
    // Bare, from the PIN page: the end comes from the token itself.
    let t = parse_token_input(&format!("  {JWT}\n"), now).unwrap();
    assert_eq!((t.access_token.as_str(), t.expires_at, t.refresh_token.as_str()), (JWT, 1_800_000_000, ""));
    // The address the browser ended on, or only its fragment: `expires_in` wins.
    let t = parse_token_input(&format!("http://127.0.0.1:47321/callback#access_token={JWT}&token_type=Bearer&expires_in=31536000"), now).unwrap();
    assert_eq!((t.access_token.as_str(), t.expires_at), (JWT, now + 31_536_000));
    let t = parse_token_input(&format!("access_token={JWT}&token_type=Bearer"), now).unwrap();
    assert_eq!(t.expires_at, 1_800_000_000);
    // A refusal, nonsense, and an ended token.
    assert!(parse_token_input("http://127.0.0.1:47321/callback?error=access_denied", now).unwrap_err().contains("access_denied"));
    assert!(parse_token_input("", now).unwrap_err().contains("Paste"));
    assert!(parse_token_input("12345", now).unwrap_err().contains("isn't an AniList token"));
    assert!(parse_token_input("a.b c.d", now).is_err());
    assert!(parse_token_input(JWT, 1_900_000_000).unwrap_err().contains("expired"));
    // A token with no readable end lasts a year.
    let odd = format!("{}.{}.{}", "x".repeat(20), "!!".repeat(10), "y".repeat(20));
    assert_eq!(parse_token_input(&odd, now).unwrap().expires_at, now + YEAR);
}

#[test]
fn debug_hides_the_token() {
    let t = parse_token_input(JWT, 1_700_000_000).unwrap();
    assert!(!format!("{t:?}").contains("eyJ"));
}

#[test]
fn the_viewer_reads_with_avatar_join_date_and_statistics() {
    let (id, u) = parse_viewer(data(VIEWER_JSON)).unwrap();
    assert_eq!((id, u.name.as_str()), (424242, "demo_user"));
    assert_eq!(u.picture.as_deref(), Some("https://s4.anilist.example.invalid/user/avatar/large/b424242.png"));
    assert_eq!(u.profile.joined.as_deref(), Some("2019-03-02"));
    let s = u.profile.stats.unwrap();
    assert_eq!((s.watching, s.completed, s.on_hold, s.plan_to_watch, s.dropped, s.episodes), (2, 3, 1, 1, 0, 131), "a rewatch counts as completed");
    assert!((s.days - 2.183).abs() < 0.01 && (s.mean_score - 7.45).abs() < 0.001);
    assert_eq!(u.profile.score_format, ScoreFormat::Point5);
    // A mean in the user's own format still shows out of 10.
    let five = data(&VIEWER_JSON.replace("\"meanScore\":74.5", "\"meanScore\":3.5"));
    assert!((parse_viewer(five).unwrap().1.profile.stats.unwrap().mean_score - 7.0).abs() < 0.001);
    let none = data(&VIEWER_JSON.replace("\"mediaListOptions\":{\"scoreFormat\":\"POINT_5\"},", ""));
    assert_eq!(parse_viewer(none).unwrap().1.profile.score_format, ScoreFormat::Point10, "no format: 1-10");
    assert!(parse_viewer(json!({ "Viewer": null })).is_err());
}

#[test]
fn the_list_maps_statuses_scores_formats_and_airing() {
    let (items, more) = parse_list(data(LIST1)).unwrap();
    assert!(more);
    assert_eq!(items.len(), 2, "an entry in a custom list too is read once");
    let lantern = &items[0];
    assert_eq!((lantern.status, lantern.progress, lantern.score, lantern.rewatching, lantern.updated_at), (Status::Watching, 6, Score::from_points(85), false, 1_763_200_000));
    let m = &lantern.media;
    assert_eq!((m.id, m.title.as_str(), m.title_en.as_deref(), m.title_ja.as_deref()), (170001, "Kirigaoka no Lantern", Some("Lanterns of Kirigaoka"), Some("霧ヶ丘のランタン")));
    assert_eq!((m.format.as_str(), m.air_status.as_str(), m.episodes, m.start_date.as_deref()), ("tv", "currently_airing", Some(12), Some("2026-10-03")));
    assert_eq!(m.next_airing, Some(NextAiring { episode: 8, at: 1_795_271_400 }));
    assert_eq!(m.id_mal, Some(59001), "kept for mirroring later");
    assert_eq!(m.broadcast, Some(airing::Broadcast { day: 5, minute: Some(23 * 60 + 30) }), "Saturday 23:30 JST");
    assert_eq!(m.cover_url.as_deref(), Some("https://s4.anilist.example.invalid/media/anime/cover/small/bx170001.jpg"));
    let velvet = &items[1];
    assert_eq!((velvet.status, velvet.rewatching, velvet.times_rewatched, velvet.score), (Status::Completed, true, 1, None), "REPEATING is a rewatch of a completed show");
    assert_eq!((velvet.media.format.as_str(), velvet.media.air_status.as_str(), velvet.media.start_date.as_deref()), ("tv", "finished_airing", Some("2024-04")));
    assert_eq!(velvet.media.cover_url.as_deref(), Some("https://s4.anilist.example.invalid/media/anime/cover/medium/bx170002.jpg"));

    let (items, more) = parse_list(data(LIST2)).unwrap();
    assert!(!more);
    let got: Vec<_> = items.iter().map(|i| (i.media.id, i.status, i.score, i.media.format.as_str(), i.media.air_status.as_str())).collect();
    assert_eq!(
        got,
        [
            (170003, Status::PlanToWatch, None, "movie", "not_yet_aired"),
            (170004, Status::OnHold, Score::from_points(42), "ona", "currently_airing"),
            (170005, Status::Dropped, Score::from_points(6), "ova", "finished_airing"),
            (170006, Status::Completed, Score::from_points(100), "tv", "finished_airing"),
        ]
    );
    assert_eq!(items[0].media.start_date.as_deref(), Some("2027"));
    assert_eq!(items[3].times_rewatched, 2);
}

#[test]
fn scores_keep_all_100_points() {
    // The 73 → 7 rounding of 0.2.0 is gone: Kotora keeps what AniList has.
    let got = [0.0, 4.0, 44.6, 73.0, 100.0, 120.0, f32::NAN].map(|r| score100(r).map(Score::points));
    assert_eq!(got, [None, Some(4), Some(45), Some(73), Some(100), Some(100), None]);
}

#[test]
fn fetch_list_asks_who_then_reads_every_chunk_with_the_bearer_only_to_anilist() {
    let (dir, tokens) = token_dir("list", Some(i64::MAX));
    let (c, seen, _) = client(vec![ok(VIEWER_JSON), ok(LIST1), ok(LIST2)]);
    let mut al = AniList::new(c, tokens);
    let items = al.fetch_list().unwrap();
    assert_eq!(items.len(), 6);
    // The Profile refresh right after reuses the Viewer: no fourth request.
    assert_eq!(al.user().unwrap().name, "demo_user");
    let seen = seen.lock().unwrap();
    assert_eq!(seen.len(), 3);
    assert!(seen.iter().all(|(url, bearer, _)| url == "https://graphql.anilist.co" && bearer.as_deref() == Some(JWT)));
    assert!(seen[0].2["query"].as_str().unwrap().contains("Viewer"));
    assert_eq!(seen[1].2["variables"], json!({ "user": 424242, "chunk": 1 }));
    assert_eq!(seen[2].2["variables"]["chunk"], 2);
    assert!(seen[1].2["query"].as_str().unwrap().contains("type: ANIME"), "anime only");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn no_token_or_an_ended_one_means_sign_in_again_without_a_request() {
    for (tag, at) in [("none", None), ("ended", Some(1))] {
        let (dir, tokens) = token_dir(tag, at);
        let (c, seen, _) = client(vec![]);
        let mut al = AniList::new(c, tokens);
        assert_eq!(al.get_entry(1), Err(ServiceError::SignInAgain));
        assert_eq!(al.fetch_list(), Err(ServiceError::SignInAgain));
        assert!(seen.lock().unwrap().is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }
}

#[test]
fn a_refused_token_means_sign_in_again() {
    let (dir, tokens) = token_dir("refused", Some(i64::MAX));
    let (c, _, _) = client(vec![status(400, r#"{"errors":[{"message":"Invalid token","status":400}],"data":null}"#), status(401, "")]);
    let mut al = AniList::new(c, tokens);
    assert_eq!(al.get_entry(1), Err(ServiceError::SignInAgain));
    assert_eq!(al.update_entry(1, &Change { progress: Some(2), ..Default::default() }), Err(ServiceError::SignInAgain));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_429_waits_for_retry_after_then_succeeds_and_endless_ones_give_up() {
    let r429 = |after| Ok(Response { status: 429, retry_after: after, body: r#"{"errors":[{"message":"Too Many Requests.","status":429}]}"#.into() });
    let (mut c, seen, waits) = client(vec![r429(Some(7)), ok(VIEWER_JSON)]);
    assert_eq!(c.viewer(JWT).unwrap().0, 424242);
    assert_eq!(seen.lock().unwrap().len(), 2);
    assert!(waits.lock().unwrap().iter().any(|w| *w >= Duration::from_secs(6)), "waited for Retry-After: {:?}", waits.lock().unwrap());
    let (mut c, _, _) = client(vec![r429(None), r429(None), r429(None), r429(None)]);
    assert_eq!(c.viewer(JWT).unwrap_err(), ServiceError::RateLimited);
}

#[test]
fn errors_are_sorted_into_offline_and_other() {
    let (mut c, _, _) = client(vec![
        Err("dns".into()),
        status(502, "<html>"),
        status(403, r#"{"errors":[{"message":"The AniList API has been temporarily disabled.","status":403}]}"#),
        status(400, r#"{"errors":[{"message":"Validation error: status","status":400}]}"#),
        ok(r#"{"errors":[{"message":"Something odd"}],"data":null}"#),
    ]);
    assert!(matches!(c.viewer(JWT), Err(ServiceError::Offline(m)) if m.contains("no answer")));
    assert!(matches!(c.viewer(JWT), Err(ServiceError::Offline(m)) if m.contains("502")));
    assert!(matches!(c.viewer(JWT), Err(ServiceError::Offline(m)) if m.contains("403")), "maintenance: try again later");
    assert!(matches!(c.viewer(JWT), Err(ServiceError::Other(m)) if m == "AniList answered HTTP 400 (Validation error: status)"));
    assert!(matches!(c.viewer(JWT), Err(ServiceError::Other(m)) if m.contains("Something odd")));
}

#[test]
fn reads_one_entry_or_none() {
    let entry = r#"{"data":{"Media":{"id":170002,"mediaListEntry":{"id":9002,"mediaId":170002,"status":"REPEATING","progress":3,"repeat":1,"score":0,"updatedAt":1763100000}}}}"#;
    let (mut c, seen, _) = client(vec![ok(entry), ok(r#"{"data":{"Media":{"id":5,"mediaListEntry":null}}}"#), status(404, r#"{"errors":[{"message":"Not Found.","status":404}],"data":{"Media":null}}"#)]);
    let r = c.fetch_entry(JWT, 170002).unwrap().unwrap();
    assert_eq!((r.values.status, r.values.rewatching, r.values.times_rewatched, r.values.progress, r.updated_at), (Status::Completed, true, 1, 3, 1_763_100_000));
    assert_eq!(seen.lock().unwrap()[0].2["variables"], json!({ "id": 170002 }));
    assert_eq!(c.fetch_entry(JWT, 5).unwrap(), None);
    assert_eq!(c.fetch_entry(JWT, 6).unwrap(), None, "no such anime: not on the list");
}

#[test]
fn a_change_sends_only_its_fields_with_anilists_names() {
    let vars = |c: Change| save_variables(7, &c, None);
    assert_eq!(vars(Change { progress: Some(5), ..Default::default() }), json!({ "mediaId": 7, "progress": 5 }));
    assert_eq!(vars(Change { status: Some(Status::OnHold), ..Default::default() }), json!({ "mediaId": 7, "status": "PAUSED" }));
    assert_eq!(vars(Change { status: Some(Status::PlanToWatch), ..Default::default() })["status"], "PLANNING");
    assert_eq!(vars(Change { score: Some(ten(8)), ..Default::default() }), json!({ "mediaId": 7, "scoreRaw": 80 }), "AniList shows it in the user's format");
    assert_eq!(vars(Change { score: Some(None), ..Default::default() }), json!({ "mediaId": 7, "scoreRaw": 0 }), "0 removes the score");
    // A rewatch starts as REPEATING at 0, and the last episode ends it with one more in the count.
    let done = Values { times_rewatched: 1, ..Values::new(Status::Completed, 12, ten(8)) };
    let start = Change::start_rewatch(&done).unwrap();
    assert_eq!(vars(start), json!({ "mediaId": 7, "status": "REPEATING", "progress": 0 }));
    let rewatching = start.apply(done);
    let end = Change { progress: Some(12), ..Default::default() }.completes(&Values { progress: 11, ..rewatching }, Some(12));
    assert_eq!(vars(end), json!({ "mediaId": 7, "status": "COMPLETED", "progress": 12, "repeat": 2 }));
    // The rewatch switched off alone: COMPLETED only when AniList has it REPEATING.
    let off = Change { rewatching: Some(false), ..Default::default() };
    assert_eq!(save_variables(7, &off, Some(&rewatching)), json!({ "mediaId": 7, "status": "COMPLETED" }));
    assert_eq!(save_variables(7, &off, Some(&done)), json!({ "mediaId": 7 }));
    // An add: status and progress.
    assert_eq!(vars(Change { status: Some(Status::Watching), progress: Some(3), ..Default::default() }), json!({ "mediaId": 7, "status": "CURRENT", "progress": 3 }));
}

#[test]
fn save_sends_the_mutation_and_returns_the_saved_entry() {
    let saved = r#"{"data":{"SaveMediaListEntry":{"id":9001,"mediaId":170001,"status":"CURRENT","progress":7,"repeat":0,"score":85,"updatedAt":1763300000}}}"#;
    let (mut c, seen, _) = client(vec![ok(saved)]);
    let r = c.save_entry(JWT, 170001, &Change { progress: Some(7), ..Default::default() }).unwrap();
    assert_eq!((r.values.progress, r.values.score, r.updated_at), (7, Score::from_points(85), 1_763_300_000));
    let seen = seen.lock().unwrap();
    assert!(seen[0].2["query"].as_str().unwrap().starts_with("mutation"));
    assert_eq!(seen[0].2["variables"], json!({ "mediaId": 170001, "progress": 7 }));
    let (mut c, _, _) = client(vec![]);
    assert!(c.save_entry(JWT, 1, &Change::default()).is_err(), "nothing to send, nothing sent");
}

#[test]
fn ending_a_rewatch_alone_reads_the_entry_first() {
    let repeating = r#"{"data":{"Media":{"id":170002,"mediaListEntry":{"id":9002,"mediaId":170002,"status":"REPEATING","progress":3,"repeat":1,"score":0,"updatedAt":1763100000}}}}"#;
    let saved = r#"{"data":{"SaveMediaListEntry":{"id":9002,"mediaId":170002,"status":"COMPLETED","progress":3,"repeat":1,"score":0,"updatedAt":1763400000}}}"#;
    let (mut c, seen, _) = client(vec![ok(repeating), ok(saved)]);
    let r = c.save_entry(JWT, 170002, &Change { rewatching: Some(false), ..Default::default() }).unwrap();
    assert_eq!((r.values.status, r.values.rewatching), (Status::Completed, false));
    assert_eq!(seen.lock().unwrap()[1].2["variables"], json!({ "mediaId": 170002, "status": "COMPLETED" }));
}

#[test]
fn delete_finds_the_entry_id_then_removes_it() {
    let entry = r#"{"data":{"Media":{"id":170005,"mediaListEntry":{"id":9005,"mediaId":170005,"status":"DROPPED","progress":1,"repeat":0,"score":6,"updatedAt":1760000000}}}}"#;
    let (mut c, seen, _) = client(vec![ok(entry), ok(r#"{"data":{"DeleteMediaListEntry":{"deleted":true}}}"#), ok(r#"{"data":{"Media":{"id":3,"mediaListEntry":null}}}"#)]);
    c.delete_entry(JWT, 170005).unwrap();
    assert_eq!(seen.lock().unwrap()[1].2["variables"], json!({ "id": 9005 }), "the entry's id, not the anime's");
    c.delete_entry(JWT, 3).unwrap();
    assert_eq!(seen.lock().unwrap().len(), 3, "not on the list: nothing to delete");
}

#[test]
fn search_reads_rows_and_skips_short_queries() {
    let (mut c, seen, _) = client(vec![ok(SEARCH), ok(SEARCH)]);
    assert!(c.browse(JWT, " ab ", 10).unwrap().is_empty());
    let hits = c.browse(JWT, "velvet", 40).unwrap();
    assert_eq!(seen.lock().unwrap()[0].2["variables"], json!({ "q": "velvet", "n": 25 }));
    assert!(seen.lock().unwrap()[0].2["query"].as_str().unwrap().contains("isAdult: false"));
    let h = &hits[0];
    assert_eq!((h.id, h.title.as_str(), h.format.as_str(), h.episodes, h.mean), (170002, "Velvet Orchard", "tv", Some(24), Some(6.6)));
    assert_eq!((h.season_text().as_deref(), h.title_ja.as_deref(), h.air_status.as_str()), (Some("Spring 2024"), Some("ベルベット果樹園"), "finished_airing"));
    let found = c.search(JWT, "velvet").unwrap();
    assert_eq!((found[0].id, found[0].other_titles.clone()), (170002, vec!["ベルベット果樹園".to_string(), "VelOr".to_string()]));
    assert_eq!(found[1].title, "Velvet Orchard: Harvest");
}

#[test]
fn details_read_every_field_and_the_users_entry() {
    let d = parse_details(data(DETAILS)).unwrap();
    assert_eq!((d.id, d.title.as_str(), d.format.as_str(), d.episodes, d.air_status.as_str()), (170001, "Kirigaoka no Lantern", "tv", Some(12), "currently_airing"));
    assert_eq!((d.season_text().as_deref(), d.source.as_str(), d.minutes, d.mean), (Some("Fall 2026"), "light_novel", Some(24), Some(8.1)));
    assert_eq!((d.rank, d.popularity, d.members), (Some(120), Some(300), Some(52011)), "all-time ranks only");
    assert_eq!(d.studios, ["Studio Hoshi"]);
    assert_eq!(d.genres, ["Fantasy", "Slice of Life"]);
    assert_eq!(d.synopsis, "A lamp-maker's apprentice\n\nfinds a town that only appears in fog. (Made up for tests.) & more");
    assert_eq!(d.cover_url.as_deref(), Some("https://s4.anilist.example.invalid/media/anime/cover/medium/bx170001.jpg"));
    assert_eq!(d.cover_small.as_deref(), Some("https://s4.anilist.example.invalid/media/anime/cover/small/bx170001.jpg"));
    let next = d.media().next_airing;
    let mine = d.mine.unwrap();
    assert_eq!((mine.status.as_str(), mine.progress, mine.score, mine.start_date.as_deref(), mine.finish_date), ("watching", 6, Score::from_points(85), Some("2026-10-04"), None));
    assert_eq!(next, Some(NextAiring { episode: 8, at: 1_795_271_400 }));
}

#[test]
fn a_season_page_reads_shows_mine_and_exact_airing() {
    let (shows, more) = parse_season(data(SEASON)).unwrap();
    assert!(more);
    assert_eq!(shows.len(), 2);
    assert_eq!((shows[0].members, shows[0].mine.clone(), shows[0].mean), (Some(52011), Some(("watching".to_string(), 6)), Some(8.1)));
    assert_eq!(shows[0].next_airing, Some(NextAiring { episode: 8, at: 1_795_271_400 }));
    assert_eq!(airing::Timetable::of(&shows[0]).map(|t| t.aired(1_795_271_400 - 60)), Some(7));
    assert_eq!((shows[1].air_status.as_str(), shows[1].start_date.as_deref(), shows[1].mine.clone()), ("not_yet_aired", Some("2026-12"), None));
    let (mut c, seen, _) = client(vec![ok(SEASON)]);
    c.season(JWT, airing::Season { year: 2026, quarter: 3 }, 1).unwrap();
    assert_eq!(seen.lock().unwrap()[0].2["variables"], json!({ "season": "FALL", "year": 2026, "page": 2 }));
}

#[cfg(feature = "desktop")]
#[test]
fn the_airing_schedule_is_public_and_leaves_out_adult_and_broken_rows() {
    let (rows, more) = parse_schedule(data(SCHEDULE)).unwrap();
    assert!(more);
    assert_eq!(rows.iter().map(|r| (r.anilist, r.mal, r.episode, r.at)).collect::<Vec<_>>(), [(170001, Some(60001), 8, 1_795_271_400), (170020, None, 3, 1_795_275_000)]);
    assert_eq!((rows[0].show.title_en.as_deref(), rows[0].show.members, rows[0].show.format.as_str()), (Some("Lanterns of Kirigaoka"), Some(52011), "tv"));
    assert_eq!(rows[1].show.format, "ona");
    let (mut c, seen, _) = client(vec![ok(SCHEDULE)]);
    c.schedule(1_795_219_200, 1_795_305_600, 0).unwrap();
    let seen = seen.lock().unwrap();
    assert_eq!(seen[0].1, None, "no token for public data");
    assert_eq!(seen[0].2["variables"], json!({ "from": 1_795_219_199, "to": 1_795_305_600, "page": 1 }), "airingAt_greater is strict: a second earlier");
    assert!(seen[0].2["query"].as_str().unwrap().contains("airingSchedules(airingAt_greater: $from, airingAt_lesser: $to, sort: TIME)"));
}

#[test]
fn sign_in_checks_the_token_before_saving_it() {
    let (dir, tokens) = token_dir("signin", None);
    let path = tokens.path().to_path_buf();
    let token = parse_token_input(JWT, 1_700_000_000).unwrap();
    let (c, _, _) = client(vec![status(400, r#"{"errors":[{"message":"Invalid token","status":400}]}"#), ok(VIEWER_JSON)]);
    let mut al = AniList::new(c, TokenStore::new(path.clone()));
    assert_eq!(al.complete_sign_in(&token), Err(ServiceError::SignInAgain));
    assert_eq!(TokenStore::new(path.clone()).load_anilist(), None, "a refused token is never saved");
    assert_eq!(al.complete_sign_in(&token).unwrap().name, "demo_user");
    assert_eq!(TokenStore::new(path).load_anilist(), Some(token));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn mal_ids_map_to_anilist_media_fifty_a_request() {
    const BY_MAL: &str = include_str!("fixtures/by-mal.json");
    let empty = r#"{"data":{"Page":{"pageInfo":{"hasNextPage":false},"media":[]}}}"#;
    // 120 ids: three requests (50, 50, 20); the fixture answers the first.
    let ids: Vec<u32> = (1001..1121).collect();
    let (mut c, seen, _) = client(vec![ok(BY_MAL), ok(empty), ok(empty)]);
    let got = c.media_by_mal("tok", &ids).unwrap();
    let seen = seen.lock().unwrap();
    assert_eq!(seen.len(), 3);
    let sizes: Vec<usize> = seen.iter().map(|(_, _, b)| b["variables"]["ids"].as_array().unwrap().len()).collect();
    assert_eq!(sizes, vec![50, 50, 20]);
    assert!(seen[0].2["query"].as_str().unwrap().contains("idMal_in"));
    // One media per MAL id (the first: not the recap), and none for ids not asked.
    let pairs: Vec<(u32, Option<u32>)> = got.iter().map(|m| (m.id, m.id_mal)).collect();
    assert_eq!(pairs, vec![(171001, Some(1001)), (171004, Some(1004))]);
    assert_eq!(got[1].title, "Shizuka na Niwa");
}

#[test]
fn air_times_by_mal_id_ask_without_a_token_and_match_every_id() {
    // 101 has two AniList entries (the one with a next episode wins), 102 none ahead, 103 isn't on AniList.
    let body = r#"{"data":{"Page":{"media":[
        {"idMal":101,"nextAiringEpisode":null},
        {"idMal":101,"nextAiringEpisode":{"episode":7,"airingAt":1795271400}},
        {"idMal":102,"nextAiringEpisode":null},
        {"idMal":999,"nextAiringEpisode":{"episode":2,"airingAt":1795000000}}]}}}"#;
    let (mut c, seen, _) = client(vec![ok(body)]);
    let got = c.next_airing_by_mal(&[101, 102, 103]).unwrap();
    assert_eq!(got, vec![(101, Some(NextAiring { episode: 7, at: 1_795_271_400 })), (102, None), (103, None)]);
    let seen = seen.lock().unwrap();
    let (url, bearer, req) = &seen[0];
    assert_eq!((url.as_str(), bearer), ("https://graphql.anilist.co", &None), "public data: no token");
    assert_eq!(req["variables"]["ids"], json!([101, 102, 103]));
    let q = req["query"].as_str().unwrap();
    assert!(q.contains("idMal_in: $ids") && q.contains("nextAiringEpisode { episode airingAt }") && !q.contains("mediaListEntry"));
}

#[test]
fn air_times_go_fifty_ids_a_request() {
    let empty = r#"{"data":{"Page":{"media":[]}}}"#;
    let (mut c, seen, _) = client(vec![ok(empty), ok(empty)]);
    let ids: Vec<u32> = (1..=60).collect();
    assert_eq!(c.next_airing_by_mal(&ids).unwrap().len(), 60);
    let seen = seen.lock().unwrap();
    let sizes: Vec<usize> = seen.iter().map(|(_, _, b)| b["variables"]["ids"].as_array().unwrap().len()).collect();
    assert_eq!(sizes, vec![50, 10]);
}

#[test]
fn air_times_never_retry_a_429_and_pass_on_its_retry_after() {
    let r429 = |after| Ok(Response { status: 429, retry_after: after, body: r#"{"errors":[{"message":"Too Many Requests.","status":429}]}"#.into() });
    let (mut c, seen, _) = client(vec![r429(Some(42))]);
    assert_eq!(c.next_airing_by_mal(&[1]), Err(AirFail::Wait(42)));
    assert_eq!(seen.lock().unwrap().len(), 1, "one request, no retry");
    let (mut c, _, _) = client(vec![r429(None)]);
    assert_eq!(c.next_airing_by_mal(&[1]), Err(AirFail::Wait(60)), "no Retry-After: a minute");
    // No answer, a server error, an unreadable answer: failed.
    let (mut c, _, _) = client(vec![Err("timed out".into())]);
    assert_eq!(c.next_airing_by_mal(&[1]), Err(AirFail::Failed));
    let (mut c, _, _) = client(vec![status(500, "")]);
    assert_eq!(c.next_airing_by_mal(&[1]), Err(AirFail::Failed));
    let (mut c, _, _) = client(vec![ok("not json")]);
    assert_eq!(c.next_airing_by_mal(&[1]), Err(AirFail::Failed));
}

#[cfg(feature = "desktop")]
#[test]
fn a_chain_link_asks_public_data_and_reads_prequels_and_sequels() {
    use crate::recognize::chain::{Edge, Query};
    let body = r#"{"data":{"Media":{"id":1002,"idMal":502,"title":{"romaji":"Lanterns of Kirigaoka Part 2","english":null},
        "format":"TV","episodes":null,"status":"RELEASING","nextAiringEpisode":{"episode":10},
        "relations":{"edges":[
            {"relationType":"PREQUEL","node":{"id":1001,"type":"ANIME","format":"TV"}},
            {"relationType":"SEQUEL","node":{"id":1005,"type":"ANIME","format":"MOVIE"}},
            {"relationType":"ADAPTATION","node":{"id":9001,"type":"MANGA","format":"NOVEL"}},
            {"relationType":"SIDE_STORY","node":{"id":1009,"type":"ANIME","format":"ONA"}}]}}}}"#;
    let (mut c, seen, _) = client(vec![ok(body), status(404, r#"{"errors":[{"message":"Not Found.","status":404}],"data":{"Media":null}}"#)]);
    let l = c.chain_link(Query::Mal(502)).unwrap().unwrap();
    assert_eq!((l.anilist, l.mal, l.title.as_str(), l.format.as_str()), (1002, Some(502), "Lanterns of Kirigaoka Part 2", "TV"));
    assert_eq!((l.episodes, l.releasing, l.next_episode), (None, true, Some(10)));
    assert_eq!(l.prequels, vec![Edge { id: 1001, format: "TV".into() }]);
    assert_eq!(l.sequels, vec![Edge { id: 1005, format: "MOVIE".into() }]);
    assert_eq!(c.chain_link(Query::AniList(77)).unwrap(), None);
    let seen = seen.lock().unwrap();
    assert_eq!((seen[0].0.as_str(), &seen[0].1), ("https://graphql.anilist.co", &None), "public data: no token");
    assert_eq!(seen[0].2["variables"], json!({ "mal": 502 }));
    assert_eq!(seen[1].2["variables"], json!({ "id": 77 }));
    assert!(seen[0].2["query"].as_str().unwrap().contains("relationType(version: 2)"));
}

#[cfg(feature = "desktop")]
#[test]
fn a_chain_link_passes_a_429_on() {
    use crate::recognize::chain::Query;
    let r429 = Ok(Response { status: 429, retry_after: Some(30), body: r#"{"errors":[{"message":"Too Many Requests.","status":429}]}"#.into() });
    let (mut c, _, _) = client(vec![r429, Err("offline".into())]);
    assert_eq!(c.chain_link(Query::AniList(1)), Err(AirFail::Wait(30)));
    assert_eq!(c.chain_link(Query::AniList(1)), Err(AirFail::Failed));
}
