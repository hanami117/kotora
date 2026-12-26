//! Recognition tests. Every title and file name here is made up.

use super::*;
use crate::store::tests::item;
use crate::{ListItem, Status};

/// Made-up titles without numbers in them (a number in a title is its own test below).
const TITLES: [&str; 10] = [
    "Lanterns of Kirigaoka",
    "Starfall Delivery Service",
    "Kumo to Kaze no Ryokan",
    "Ghost of the Library Stacks",
    "The Ninth Shrine Maiden",
    "Harbor Lights Overtime",
    "Paper Crane Detective",
    "Mikan-iro no Sora",
    "Clockwork Tanuki",
    "Re:Bloom Academy",
];

/// Naming patterns seen in the wild, with `{T}` the title and `{E}` the two-digit episode.
const PATTERNS: [&str; 8] = [
    "[Hoshi] {T} - {E} [1080p].mkv",
    "[Hoshi] {T} - {E} (1080p) [A1B2C3D4].mkv",
    "{T} - {E}.mkv",
    "[Kumo-Subs]_{U}_-_{E}_[720p].mkv",
    "{T} E{E} [1080p].mp4",
    "[Tsuki] {T} {E} [BD 1080p HEVC FLAC].mkv",
    "{T} - {E}v2 [1080p].mkv",
    "[Hoshi] {T} - Episode {E} [1080p].mkv",
];

/// 240 names: every title, pattern and three episodes. Title and episode must come back.
#[test]
fn the_corpus_parses() {
    let mut fails = Vec::new();
    let mut n = 0;
    for t in TITLES {
        for pat in PATTERNS {
            for ep in [1u32, 6, 12] {
                let name = pat.replace("{T}", t).replace("{U}", &t.replace(' ', "_")).replace("{E}", &format!("{ep:02}"));
                n += 1;
                let p = parse(&format!("/media/anime/{name}")).unwrap_or_default();
                if normalize(&p.title) != normalize(t) || p.episode != Some(ep) {
                    fails.push(format!("{name} → {:?} ep {:?}", p.title, p.episode));
                }
            }
        }
    }
    assert!(n >= 200);
    assert!(fails.is_empty(), "{} of {n} wrong:\n{}", fails.len(), fails.join("\n"));
}

#[test]
fn seasons_groups_and_folders() {
    let p = parse("/v/[Hoshi] Starfall Delivery Service S2 - 03 [1080p].mkv").unwrap();
    assert_eq!((p.title.as_str(), p.season, p.episode), ("Starfall Delivery Service", Some(2), Some(3)));
    assert_eq!((p.group.as_deref(), p.resolution.as_deref()), (Some("Hoshi"), Some("1080p")));
    assert_eq!(p.key(), "starfall delivery service#2");

    let p = parse("/v/Starfall Delivery Service 2nd Season - 03.mkv").unwrap();
    assert_eq!((p.episode, p.key().as_str()), (Some(3), "starfall delivery service#2"));

    // No title in the name: the folder's.
    let p = parse("/media/anime/[Hoshi] Lanterns of Kirigaoka/06.mkv").unwrap();
    assert_eq!((p.title.as_str(), p.episode, p.group.as_deref()), ("Lanterns of Kirigaoka", Some(6), Some("Hoshi")));
    assert!(parse("/06.mkv").is_none());
    assert!(parse("").is_none());

    // A folder that only says where files are kept gives no title (a search for "Downloads"
    // found an anime close to it, and the file showed as that).
    for path in [
        "/home/someone/Downloads/123456789012.webm",
        "/home/someone/Videos/06.mkv",
        "/home/someone/Desktop/06.mkv",
        "/srv/Anime/06.mkv",
        "/home/someone/Scaricati/06.mkv",
        "/home/someone/Téléchargements/06.mkv",
        "/home/someone/ダウンロード/06.mkv",
        "/home/someone/New Folder (2)/06.mkv",
        // A home folder, a drive's top folder.
        "/home/someone/06.mkv",
        "/Users/someone/06.mkv",
        "/mnt/Disk/06.mkv",
        "/media/Disk/06.mkv",
        "/Volumes/Disk/06.mkv",
        "/run/media/someone/Disk/06.mkv",
    ] {
        assert_eq!(parse(path), None, "{path}");
    }
    // A show's folder anywhere still names it, and a file with a title needs no folder.
    for path in [
        "/home/someone/Lanterns of Kirigaoka/06.mkv",
        "/home/someone/Downloads/Lanterns of Kirigaoka/06.mkv",
        "/mnt/Disk/Lanterns of Kirigaoka/06.mkv",
        "/run/media/someone/Disk/Lanterns of Kirigaoka/06.mkv",
        "/home/someone/Downloads/[Hoshi] Lanterns of Kirigaoka - 06 [1080p].mkv",
    ] {
        let p = parse(path).unwrap_or_default();
        assert_eq!((p.title.as_str(), p.episode), ("Lanterns of Kirigaoka", Some(6)), "{path}");
    }

    // A number in the title stays in it.
    let p = parse("/v/[Hoshi] Neon Ronin 2099 - 04 [1080p].mkv").unwrap();
    assert_eq!((p.title.as_str(), p.episode), ("Neon Ronin 2099", Some(4)));
}

#[test]
fn normalising_and_seasons_in_titles() {
    assert_eq!(normalize("Re:Bloom  Academy!"), "re bloom academy");
    assert_eq!(normalize("Kirigaoka's Lanterns"), "kirigaokas lanterns");
    assert_eq!(normalize("ほしぞら郵便"), "ほしぞら郵便");
    assert_eq!(split_season("starfall delivery service 2nd season"), ("starfall delivery service".into(), Some(2)));
    assert_eq!(split_season("starfall delivery service season 3"), ("starfall delivery service".into(), Some(3)));
    assert_eq!(split_season("starfall delivery service s2"), ("starfall delivery service".into(), Some(2)));
    assert_eq!(split_season("starfall delivery service ii"), ("starfall delivery service".into(), Some(2)));
    assert_eq!(split_season("neon ronin 2099"), ("neon ronin 2099".into(), None));
    assert_eq!(split_season("season"), ("season".into(), None));
    assert_eq!(split_season("season 2"), ("season 2".into(), None));
    assert_eq!(split_season("starfall delivery service third season"), ("starfall delivery service".into(), Some(3)));
    assert_eq!(split_season("starfall delivery service 2nd season the long night"), ("starfall delivery service the long night".into(), Some(2)));
    assert_eq!(split_season("ほしぞら郵便 第3期"), ("ほしぞら郵便".into(), Some(3)));
    assert_eq!(split_season("ほしぞら郵便第3期"), ("ほしぞら郵便".into(), Some(3)));
    assert!(similarity("lanterns of kirigaoka", "lanterns of kirigaoka") == 1.0);
    assert!(similarity("lanterns of kirigaoka", "lantern of kirigaoka") > 0.9);
    assert!(similarity("lanterns of kirigaoka", "clockwork tanuki") < 0.3);
    assert_eq!(similarity("", "a"), 0.0);
}

fn list() -> Vec<ListItem> {
    let mut a = item(1, "Lanterns of Kirigaoka", Status::Watching, 5, 0);
    a.media.episodes = Some(12);
    let mut b = item(2, "Hoshizora Yuubin", Status::Watching, 1, 0);
    b.media.title_en = Some("Starfall Delivery Service".into());
    b.media.episodes = Some(12);
    let mut c = item(3, "Hoshizora Yuubin 2nd Season", Status::PlanToWatch, 0, 0);
    c.media.title_en = Some("Starfall Delivery Service Season 2".into());
    c.media.episodes = Some(12);
    let mut d = item(4, "Clockwork Tanuki", Status::Completed, 1, 0);
    d.media.episodes = Some(1);
    vec![a, b, c, d]
}

fn found(name: &str) -> Option<Found> {
    on_list(&parse(name).unwrap(), &list(), &None, &Relations::default())
}

#[test]
fn matches_the_list_by_any_title_and_season() {
    assert_eq!(found("/v/[Hoshi] Lanterns of Kirigaoka - 06 [1080p].mkv"), Some(Found::List { media_id: 1, sure: true, why: "same title in your list".into() }));
    // The English title, season 1 and season 2.
    assert!(matches!(found("/v/Starfall Delivery Service - 02.mkv"), Some(Found::List { media_id: 2, sure: true, .. })));
    assert!(matches!(found("/v/Starfall Delivery Service S2 - 03.mkv"), Some(Found::List { media_id: 3, sure: true, .. })));
    assert!(matches!(found("/v/Hoshizora Yuubin 2nd Season - 03.mkv"), Some(Found::List { media_id: 3, sure: true, .. })));
    // A typo: close, so it asks.
    assert!(matches!(found("/v/Lantern of Kirigaoka - 06.mkv"), Some(Found::List { media_id: 1, sure: false, .. })));
    // Past the episode count: asks.
    assert!(matches!(found("/v/Lanterns of Kirigaoka - 13.mkv"), Some(Found::List { media_id: 1, sure: false, why }) if why.contains("past its 12")));
    // Nothing close.
    assert_eq!(found("/v/Paper Crane Detective - 01.mkv"), None);
}

#[test]
fn the_cache_wins_and_ignores() {
    let p = parse("/v/Paper Crane Detective - 01.mkv").unwrap();
    assert_eq!(on_list(&p, &list(), &Some((4, "user".into(), String::new())), &Relations::default()), Some(Found::List { media_id: 4, sure: true, why: "you picked it".into() }));
    assert_eq!(on_list(&p, &list(), &Some((0, "ignore".into(), String::new())), &Relations::default()), Some(Found::Ignored));
    // A pick that left the list counts for nothing.
    assert_eq!(on_list(&p, &list(), &Some((99, "user".into(), String::new())), &Relations::default()), None);
}

#[test]
fn search_hits_on_and_off_the_list() {
    let hit = |id, t: &str| SearchHit { id, title: t.into(), other_titles: vec![] };
    let p = parse("/v/Hoshi - 03.mkv").unwrap();
    assert_eq!(from_search(&p, &[hit(77, "Elsewhere"), hit(2, "Hoshizora Yuubin")], &list()), Found::List { media_id: 2, sure: false, why: "found by a MyAnimeList search".into() });
    assert_eq!(from_search(&p, &[hit(77, "Elsewhere")], &list()), Found::NotOnList { media_id: 77, title: "Elsewhere".into() });
    assert_eq!(from_search(&p, &[], &list()), Found::Nothing);
}

#[test]
fn offers_only_a_new_episode() {
    let l = list();
    assert_eq!(offer(&l[0], Some(6)), Some(6));
    assert_eq!(offer(&l[0], Some(5)), None, "already counted");
    assert_eq!(offer(&l[0], Some(13)), None, "past the count");
    assert_eq!(offer(&l[0], None), None);
    assert_eq!(offer(&l[0], Some(0)), None);
    // A movie with no number: episode 1, but it's already at 1.
    assert_eq!(offer(&l[3], None), None);
    let mut movie = l[3].clone();
    movie.progress = 0;
    assert_eq!(offer(&movie, None), Some(1));
    // Rewatching offers again.
    let mut re = l[0].clone();
    re.rewatching = true;
    assert_eq!(offer(&re, Some(3)), Some(3));
}

#[test]
fn a_record_two_or_more_ahead_skips_episodes() {
    assert_eq!(skipped(5, 6), None, "the next episode");
    assert_eq!(skipped(5, 5), None);
    assert_eq!(skipped(5, 3), None, "a rewatch going back");
    assert_eq!(skipped(5, 7), Some((6, 6)));
    assert_eq!(skipped(0, 4), Some((1, 3)));
    assert_eq!(skipped(u32::MAX, 3), None);
}

#[test]
fn a_skip_is_said_in_words() {
    assert_eq!(skipped_text("episode", (6, 6)), "episode 6");
    assert_eq!(skipped_text("episode", (6, 8)), "episodes 6\u{2013}8");
    assert_eq!(skipped_text("chapter", (121, 122)), "chapters 121\u{2013}122");
}

/// Upstream anitomy's own test data, when given: `KOTORA_ANITOMY_DATA=/path/to/data.json
/// cargo test -p kotora-core anitomy_upstream -- --ignored --nocapture`. Prints how many file names
/// get the title and episode upstream expects. Not in the repo (it holds real release names).
#[test]
#[ignore]
fn anitomy_upstream() {
    let Some(path) = std::env::var_os("KOTORA_ANITOMY_DATA") else { return };
    let text = std::fs::read_to_string(path).unwrap();
    let v: serde_json::Value = serde_json::from_str(&text).unwrap();
    let cases = v.as_array().cloned().unwrap_or_default();
    let (mut ok, mut n) = (0, 0);
    for c in &cases {
        let Some(name) = c.get("file_name").and_then(|x| x.as_str()) else { continue };
        let want_title = c.get("anime_title").and_then(|x| x.as_str()).unwrap_or_default();
        let want_ep = c.get("episode_number").and_then(|x| x.as_str().map(str::to_string).or_else(|| x.as_array().and_then(|a| a.last()).and_then(|e| e.as_str()).map(str::to_string)));
        n += 1;
        let p = parse_name(name);
        let ep_ok = match &want_ep {
            Some(e) => p.episode == last_number(e),
            None => true,
        };
        if p.title == want_title && ep_ok {
            ok += 1;
        }
    }
    println!("anitomy upstream data: {ok} of {n} with the expected title and episode");
}

/// A made-up series of three seasons: season 1 and 2 completed, season 3 being watched. The
/// files name only the start of the title ("Yakusou") and the season.
fn series() -> Vec<ListItem> {
    let mut s1 = item(11, "Yakusou no Sasayaki", Status::Completed, 24, 0);
    s1.media.title_en = Some("The Herbalist Whispers".into());
    s1.media.episodes = Some(24);
    let mut s2 = item(12, "Yakusou no Sasayaki 2nd Season", Status::Completed, 24, 0);
    s2.media.title_en = Some("The Herbalist Whispers Season 2".into());
    s2.media.episodes = Some(24);
    let mut s3 = item(13, "Yakusou no Sasayaki: Kouhen", Status::Watching, 6, 0);
    s3.media.title_en = Some("The Herbalist Whispers Season 3".into());
    s3.media.title_ja = Some("ヤクソウノササヤキ 第3期".into());
    s3.media.synonyms = vec![];
    s3.media.episodes = Some(12);
    let mut other = list();
    other.extend([s1, s2, s3]);
    other
}

fn picked(id: u32) -> Cached {
    Some((id, "user".into(), String::new()))
}

#[test]
fn a_season_3_file_finds_the_season_3_entry() {
    let items = series();
    let p = parse("/v/[Hoshi] Yakusou - S03E07.mkv").unwrap();
    assert_eq!((p.season, p.key().as_str()), (Some(3), "yakusou#3"));
    // Only the English title and the Japanese one name season 3; the earlier seasons score 0.
    let c = candidates(&p, &items);
    assert_eq!(c[0].media_id, 13);
    assert!(c.iter().all(|x| x.media_id == 13 || x.score < UNSURE_AT), "{c:?}");
    let f = on_list(&p, &items, &None, &Relations::default());
    assert_eq!(f, Some(Found::List { media_id: 13, sure: true, why: "season 3 of a title in your list that starts with \u{201c}Yakusou\u{201d}".into() }));
    assert_eq!(offer(&items.iter().find(|i| i.media.id == 13).unwrap().clone(), p.episode), Some(7));
    // The full title with the season works the same; season 2 is the 2nd Season.
    let p2 = parse("/v/The Herbalist Whispers S2 - 05.mkv").unwrap();
    assert!(matches!(on_list(&p2, &items, &None, &Relations::default()), Some(Found::List { media_id: 12, sure: true, .. })));
}

#[test]
fn a_pick_of_season_1_does_not_take_a_season_3_file() {
    let items = series();
    let p = parse("/v/[Hoshi] Yakusou - S03E07.mkv").unwrap();
    // An old pick for this very key ("yakusou#3") of the completed season 1.
    let f = on_list(&p, &items, &picked(11), &Relations::default());
    assert!(
        matches!(&f, Some(Found::List { media_id: 13, sure: true, why }) if why.contains("earlier pick, Yakusou no Sasayaki, is another season")),
        "{f:?}"
    );
    // A pick for season 1 is kept under season 1's key: never looked up for this file.
    assert_ne!(parse("/v/[Hoshi] Yakusou - 07.mkv").unwrap().key(), p.key());
}

#[test]
fn a_pick_applies_to_its_season_only() {
    let items = series();
    let rel = Relations::default();
    // A pick of the season 3 entry for "yakusou#3" applies to season 3 files.
    let s3 = parse("/v/[Hoshi] Yakusou - S03E08.mkv").unwrap();
    assert_eq!(on_list(&s3, &items, &picked(13), &rel), Some(Found::List { media_id: 13, sure: true, why: "you picked it".into() }));
    // Season 1 files have their own key, so the cache has nothing for them: season 1 matches.
    let s1 = parse("/v/[Hoshi] Yakusou - S01E08.mkv").unwrap();
    assert_eq!(s1.key(), "yakusou#1");
    assert!(matches!(on_list(&s1, &items, &None, &rel), Some(Found::List { media_id: 11, .. })));
    // A pick of another season than the file's (no season 4 on the list here) waits for the
    // search: a hit naming season 4 beats it, and with none it is the user's call, kept.
    let s4 = parse("/v/[Hoshi] Yakusou - S04E01.mkv").unwrap();
    assert_eq!(on_list(&s4, &items, &picked(13), &rel), None);
    let hit = |id, t: &str| SearchHit { id, title: t.into(), other_titles: vec![] };
    let pick = from_search_picked(&s4, &[hit(11, "Yakusou no Sasayaki"), hit(91, "Yakusou no Sasayaki Movie")], &items, Some(13));
    assert_eq!(pick, Found::List { media_id: 13, sure: true, why: "you picked it".into() });
    let s4_hit = from_search_picked(&s4, &[hit(90, "Yakusou no Sasayaki 4th Season")], &items, Some(13));
    assert_eq!(s4_hit, Found::NotOnList { media_id: 90, title: "Yakusou no Sasayaki 4th Season".into() });
}

#[test]
fn files_without_a_season_keep_the_old_pick() {
    let items = series();
    let rel = Relations::default();
    // Picks from before this fix were saved as "title#1" for files without a season: they still
    // apply to such files, even a pick of season 3 (numbered on, the user's call).
    let p = parse("/v/[Hoshi] Yakusou - 07.mkv").unwrap();
    assert_eq!((p.season, p.key().as_str()), (None, "yakusou#1"));
    assert_eq!(on_list(&p, &items, &picked(13), &rel), Some(Found::List { media_id: 13, sure: true, why: "you picked it".into() }));
    assert_eq!(on_list(&p, &items, &picked(11), &rel), Some(Found::List { media_id: 11, sure: true, why: "you picked it".into() }));
    // Without a pick, a short title and no season: season 1, but only unsure.
    assert!(matches!(on_list(&p, &items, &None, &rel), Some(Found::List { media_id: 11, sure: false, .. })));
}

#[test]
fn a_search_prefers_the_files_season() {
    let items = series();
    let hit = |id, t: &str| SearchHit { id, title: t.into(), other_titles: vec![] };
    let p = parse("/v/[Hoshi] Yakusou - S04E01.mkv").unwrap();
    // Season 1 is on the list but season 4 is the file's: the hit off the list naming it wins.
    let hits = [hit(11, "Yakusou no Sasayaki"), hit(90, "Yakusou no Sasayaki 4th Season")];
    assert_eq!(from_search(&p, &hits, &items), Found::NotOnList { media_id: 90, title: "Yakusou no Sasayaki 4th Season".into() });
    // Nothing names season 4: the list's entry, unsure, saying why.
    let f = from_search(&p, &[hit(11, "Yakusou no Sasayaki"), hit(91, "Yakusou no Sasayaki Movie")], &items);
    assert_eq!(f, Found::List { media_id: 11, sure: false, why: "found by a MyAnimeList search, but the file says season 4".into() });
}

/// Review 2026-11-24 (C3): a recap numbered "12.5" is read as episode 12 (its whole part), not
/// episode 5.
#[test]
fn a_half_episode_is_not_read_as_its_decimal() {
    let p = parse("[Group] Lanterns of Kirigaoka - 12.5 [1080p].mkv").unwrap();
    assert_eq!(p.title, "Lanterns of Kirigaoka");
    assert_eq!(p.episode, Some(12), "12.5 read as episode 5 before");
    assert_eq!(last_number("12.5"), Some(12));
    assert_eq!(last_number("01-02"), Some(2));
    assert_eq!(last_number("06"), Some(6));
    assert_eq!(last_number("E07"), Some(7));
    assert_eq!(last_number("v2"), Some(2));
}

// ------------------------------------------------------------------ absolute numbering (chain)

/// Part 1 (AniList 1001, 13 episodes) and Part 2 (1002, 11), kept as fetched; AniList ids.
fn cours_rel() -> Relations {
    use chain::{Edge, Link};
    let link = |id: u32, title: &str, eps: u32, pre: Option<u32>, seq: Option<u32>| Link {
        anilist: id,
        mal: Some(id - 500),
        title: title.into(),
        format: "TV".into(),
        episodes: Some(eps),
        prequels: pre.map(|id| Edge { id, format: "TV".into() }).into_iter().collect(),
        sequels: seq.map(|id| Edge { id, format: "TV".into() }).into_iter().collect(),
        at: 1_800_000_000,
        ..Default::default()
    };
    let mut rel = Relations::default();
    rel.anilist = true;
    rel.chains.insert(link(1001, "Lanterns of Kirigaoka", 13, None, Some(1002)));
    rel.chains.insert(link(1002, "Lanterns of Kirigaoka Part 2", 11, Some(1001), None));
    rel
}

fn part2(progress: u32) -> ListItem {
    let mut it = item(1002, "Lanterns of Kirigaoka Part 2", Status::Watching, progress, 0);
    it.media.episodes = Some(11);
    it
}

fn recognise(file: &str, items: &[ListItem], rel: &Relations) -> (Found, Parsed) {
    let mut p = parse(file).unwrap();
    let found = on_list(&p, items, &None, rel).unwrap_or(Found::Nothing);
    let found = redirect(found, &mut p, items, rel);
    (found, p)
}

#[test]
fn issue_7_absolute_22_is_part_2_episode_9_and_sure() {
    let items = [part2(0)];
    let (found, p) = recognise("/v/[Hoshi] Lanterns of Kirigaoka - 22 (1080p) [A1B2C3D4].mkv", &items, &cours_rel());
    let Found::List { media_id, sure, why } = found else { panic!("{found:?}") };
    assert_eq!((media_id, sure), (1002, true));
    assert_eq!(why, "mapped from absolute numbering: episode 22 overall is episode 9 of Part 2");
    assert_eq!((p.episode, p.overall), (Some(9), Some(22)));
    // The offer is Part 2's episode 9.
    assert_eq!(offer(&items[0], p.episode), Some(9));
}

#[test]
fn without_the_chain_it_still_asks() {
    let items = [part2(0)];
    let (found, p) = recognise("/v/[Hoshi] Lanterns of Kirigaoka - 22 (1080p).mkv", &items, &Relations::default());
    assert_eq!(found, Found::List { media_id: 1002, sure: false, why: "episode 22 is past its 11".into() });
    assert_eq!((p.episode, p.overall), (Some(22), None));
}

#[test]
fn part_1_on_the_list_moves_on_to_part_2() {
    let mut p1 = item(1001, "Lanterns of Kirigaoka", Status::Completed, 13, 0);
    p1.media.episodes = Some(13);
    // Both on the list: Part 2, episode 9, sure.
    let (found, p) = recognise("/v/[Hoshi] Lanterns of Kirigaoka - 22 (1080p).mkv", &[p1.clone(), part2(8)], &cours_rel());
    assert!(matches!(found, Found::List { media_id: 1002, sure: true, .. }), "{found:?}");
    assert_eq!(p.episode, Some(9));
    // Only Part 1 on the list: Part 2 is the anime, not on the list.
    let (found, p) = recognise("/v/[Hoshi] Lanterns of Kirigaoka - 22 (1080p).mkv", &[p1], &cours_rel());
    assert_eq!(found, Found::NotOnList { media_id: 1002, title: "Lanterns of Kirigaoka Part 2".into() });
    assert_eq!((p.episode, p.overall), (Some(9), Some(22)));
}

#[test]
fn an_episode_within_the_count_is_left_alone() {
    let (found, p) = recognise("/v/[Hoshi] Lanterns of Kirigaoka Part 2 - 09 (1080p).mkv", &[part2(8)], &cours_rel());
    assert_eq!(found, Found::List { media_id: 1002, sure: true, why: "same title in your list".into() });
    assert_eq!((p.episode, p.overall), (Some(9), None));
}

#[test]
fn an_anime_relations_rule_wins_over_the_chain() {
    // A (made-up) rule says episodes 14-24 of Part 2's id are episodes 1-11 of another entry.
    let mut rel = Relations::parse("::meta\n- version: 1.3.0\n\n::rules\n- 502|?|1002:14-24 -> 503|?|1003:1-11\n").unwrap();
    rel.anilist = true;
    rel.chains = cours_rel().chains;
    let mut other = item(1003, "Lanterns of Kirigaoka Final", Status::Watching, 0, 0);
    other.media.episodes = Some(11);
    let (found, p) = recognise("/v/[Hoshi] Lanterns of Kirigaoka Part 2 - 22 (1080p).mkv", &[part2(0), other], &rel);
    assert!(matches!(found, Found::List { media_id: 1003, .. }), "{found:?}");
    assert_eq!((p.episode, p.overall), (Some(9), None));
}

#[test]
fn a_close_title_stays_unsure_with_the_chain() {
    // Close, not the title: placed, but still asks.
    let file = "/v/[Hoshi] Lanterns of Kirigaoko Pt 2 - 22 (1080p).mkv";
    let score = candidates(&parse(file).unwrap(), &[part2(0)])[0].score;
    assert!((UNSURE_AT..0.9).contains(&score), "{score}");
    let (found, p) = recognise(file, &[part2(0)], &cours_rel());
    let Found::List { media_id, sure, why } = found else { panic!("{found:?}") };
    assert_eq!((media_id, sure, p.episode), (1002, false, Some(9)));
    assert!(why.starts_with("close to a title") && why.contains("absolute numbering"), "{why}");
}

#[test]
fn a_users_pick_moves_too() {
    let mut p = parse("/v/Kirigaoka Lanterns - 22.mkv").unwrap();
    let found = redirect(Found::List { media_id: 1002, sure: true, why: "you picked it".into() }, &mut p, &[part2(0)], &cours_rel());
    assert_eq!(found, Found::List { media_id: 1002, sure: true, why: "you picked it; mapped from absolute numbering: episode 22 overall is episode 9 of Part 2".into() });
    assert_eq!(p.episode, Some(9));
}

#[test]
fn the_chain_is_wanted_only_past_the_count_and_without_a_rule() {
    let items = [part2(0)];
    let f = Found::List { media_id: 1002, sure: false, why: String::new() };
    let rel = Relations::default();
    assert_eq!(chain_wanted(&f, Some(22), &items, &rel), Some(1002));
    assert_eq!(chain_wanted(&f, Some(11), &items, &rel), None);
    assert_eq!(chain_wanted(&Found::Nothing, Some(22), &items, &rel), None);
    let mut rule = Relations::parse("::meta\n- version: 1.3.0\n\n::rules\n- 502|?|1002:14-24 -> 503|?|1003:1-11\n").unwrap();
    rule.anilist = true;
    assert_eq!(chain_wanted(&f, Some(22), &items, &rule), None);
}

// ------------------------------------------------------------------ asking to add an anime

fn found_media(title: &str, en: Option<&str>, synonyms: &[&str]) -> crate::Media {
    crate::Media { id: 7, title: title.into(), title_en: en.map(Into::into), synonyms: synonyms.iter().map(|s| s.to_string()).collect(), ..Default::default() }
}

#[test]
fn a_film_is_asked_about_only_by_its_whole_title() {
    let film = found_media("Kami Tsuru no Tantei", Some("Paper Crane Detective"), &[]);
    for file in ["[ABC]_Paper_Crane_Detective_(Dual_Audio)_[BDRip_1080p_x265_10bit]_[4C3A49B7].mkv", "Kami Tsuru no Tantei (2003) [1080p].mkv", "Paper Crane Detective.mp4"] {
        let p = parse(&format!("/v/{file}")).unwrap();
        assert_eq!(p.episode, None, "{file}");
        assert!(names(&p, &film), "{file}: {}", p.title);
    }
    // The nearest anime a search has for any other video.
    assert!(!names(&parse("/v/paper cranes.mp4").unwrap(), &film));
    assert!(!names(&parse("/v/paper crane detective making of.mp4").unwrap(), &film));
    assert!(!names(&parse("/v/paper.mp4").unwrap(), &film), "the start of a title alone says little");
    let near = found_media("Recorder", None, &[]);
    assert!(similarity("recorders", "recorder") > UNSURE_AT && !names(&parse("/v/recorders.mp4").unwrap(), &near), "close is not enough");
}

#[test]
fn an_episode_may_name_the_series_by_its_start() {
    let show = found_media("Yakusou no Sasayaki", Some("Herbs: Whispers of the Garden"), &["Whispering Herbs"]);
    for file in ["Yakusou no Sasayaki - 05.mkv", "[Hoshi] Herbs - 05 [1080p].mkv", "Whispering Herbs S01E05.mkv", "Yakusou no Sasayak - 05.mkv"] {
        assert!(names(&parse(&format!("/v/{file}")).unwrap(), &show), "{file}");
    }
    assert!(!names(&parse("/v/Garden Tour - 05.mkv").unwrap(), &show));
    // Another season than the file's is another anime.
    assert!(!names(&parse("/v/Yakusou no Sasayaki S03E05.mkv").unwrap(), &show));
    let third = found_media("Yakusou no Sasayaki 3rd Season", None, &[]);
    assert!(names(&parse("/v/Yakusou no Sasayaki S03E05.mkv").unwrap(), &third));
    assert!(!names(&parse("/v/Yakusou no Sasayaki - 05.mkv").unwrap(), &third));
}

// ------------------------------------------------------------- a season named by its subtitle

/// A made-up series whose seasons have a name and no number, as the list has them. Release names
/// number them ("S04E01") and put the season's name where an episode's title goes.
fn detective() -> Vec<ListItem> {
    let entry = |id, title: &str, en: &str, synonyms: &[&str], status, n| {
        let mut it = item(id, title, status, 0, 0);
        it.media.title_en = Some(en.into());
        it.media.synonyms = synonyms.iter().map(|s| s.to_string()).collect();
        it.media.episodes = n;
        it
    };
    vec![
        entry(21, "Kami Tsuru no Tantei", "Paper Crane's Detective", &[], Status::Completed, Some(26)),
        entry(22, "Kami Tsuru no Tantei: Garasu no Minato", "Paper Crane's Detective: The Glass Harbor", &[], Status::Completed, Some(24)),
        entry(24, "Kami Tsuru no Tantei: Garasu no Minato - Hokkyoku-hen", "Paper Crane's Detective: The Glass Harbor 2nd Season", &[], Status::Completed, Some(24)),
        entry(23, "Noon Bell Road: Kami Tsuru no Tantei", "Noon Bell Road: Paper Crane's Detective", &["NBR"], Status::PlanToWatch, None),
    ]
}

const BELL: &str = "/v/Paper.Cranes.Detective.S04E01.NOON.BELL.ROAD.1080p.NF.WEB-DL.DUAL.AAC2.0.H.264.MSubs-Hoshi.mkv";

fn hit(id: u32, t: &str, other: &[&str]) -> SearchHit {
    SearchHit { id, title: t.into(), other_titles: other.iter().map(|s| s.to_string()).collect() }
}

#[test]
fn a_season_is_known_by_its_name_after_the_episode_number() {
    let items = detective();
    let rel = Relations::default();
    let p = parse(BELL).unwrap();
    assert_eq!((p.title.as_str(), p.season, p.episode, p.subtitle.as_deref()), ("Paper Cranes Detective", Some(4), Some(1), Some("NOON BELL ROAD")));
    // No title says season 4: only the name does. The best choice in "Wrong anime…" too.
    let want = |id, name: &str| Some(Found::List { media_id: id, sure: true, why: format!("the title and \u{201c}{name}\u{201d} match your list") });
    assert_eq!(on_list(&p, &items, &None, &rel), want(23, "NOON BELL ROAD"));
    assert_eq!(candidates(&p, &items)[0].media_id, 23);
    // The name after the series, and numbered in the list's title or in the file.
    let mut numbered = items.clone();
    numbered[3].media.title_en = Some("Noon Bell Road 1st Stage".into());
    numbered[3].media.synonyms = vec!["Paper Crane's Detective: Part 4\u{2013}Noon Bell Road".into()];
    assert_eq!(on_list(&p, &numbered, &None, &rel), want(23, "NOON BELL ROAD"));
    let part = parse("/v/Paper Cranes Detective S04E01 Part 4 Noon Bell Road 1080p.mkv").unwrap();
    assert_eq!(on_list(&part, &items, &None, &rel), want(23, "Part 4 Noon Bell Road"));
    // Another title says season 2, but the whole name is the entry before it.
    let harbor = parse("/v/Paper.Cranes.Detective.S02E01.The.Glass.Harbor.1080p.WEB.mkv").unwrap();
    assert_eq!(on_list(&harbor, &items, &None, &rel), want(22, "The Glass Harbor"));
}

#[test]
fn an_episodes_own_title_names_no_season() {
    let mut items = detective();
    let rel = Relations::default();
    let found = |f: &str, items: &[ListItem]| on_list(&parse(&format!("/v/{f}")).unwrap(), items, &None, &rel);
    assert_eq!(found("Paper.Cranes.Detective.S04E02.A.Quiet.Morning.1080p.WEB.mkv", &items), None);
    assert_eq!(found("Paper.Cranes.Detective.S04E02.1080p.WEB.mkv", &items), None);
    // The whole title in the file's season comes first.
    assert!(matches!(found("Paper.Cranes.Detective.S01E05.Noon.Bell.Road.1080p.WEB.mkv", &items), Some(Found::List { media_id: 21, sure: true, .. })));
    // One word, or a part's number, is no name.
    items[3].media.title_en = Some("Paper Crane's Detective Final".into());
    items[3].media.synonyms = vec!["Paper Crane's Detective Part 2".into()];
    for f in ["Paper.Cranes.Detective.S04E12.Final.1080p.WEB.mkv", "Paper.Cranes.Detective.S04E12.Part.2.1080p.WEB.mkv"] {
        assert_eq!(found(f, &items), None, "{f}");
    }
    // Numbered by the list, and not as the file says: another season.
    let mut items = detective();
    items[3].media.synonyms = vec!["Paper Crane's Detective Season 5".into()];
    assert_eq!(on_list(&parse(BELL).unwrap(), &items, &None, &rel), None);
    // Two entries of that name: asks.
    let mut items = detective();
    let mut again = items[3].clone();
    again.media.id = 25;
    items.push(again);
    assert!(matches!(on_list(&parse(BELL).unwrap(), &items, &None, &rel), Some(Found::List { sure: false, why, .. }) if why == "2 titles in your list match"));
}

#[test]
fn a_pick_of_the_named_season_holds() {
    let items = detective();
    let rel = Relations::default();
    let p = parse(BELL).unwrap();
    // The list doesn't say it is season 4, the file's name does: no conflict, no search.
    assert_eq!(on_list(&p, &items, &picked(23), &rel), Some(Found::List { media_id: 23, sure: true, why: "you picked it".into() }));
    let f = on_list(&p, &items, &picked(22), &rel);
    assert!(matches!(&f, Some(Found::List { media_id: 23, sure: true, why }) if why.contains("earlier pick, Kami Tsuru no Tantei: Garasu no Minato, is another season")), "{f:?}");
}

#[test]
fn a_second_search_asks_for_the_seasons_name() {
    let items = &detective()[..3];
    let p = parse(BELL).unwrap();
    assert_eq!(on_list(&p, items, &None, &Relations::default()), None);
    // The title alone finds the seasons on the list; the last resort is one of them.
    let mut hits = vec![hit(22, "Kami Tsuru no Tantei: Garasu no Minato", &[]), hit(21, "Kami Tsuru no Tantei", &["Paper Crane's Detective"])];
    assert!(matches!(from_search(&p, &hits, items), Found::List { media_id: 22, sure: false, .. }));
    assert_eq!(second_search(&p, &hits), Some("NOON BELL ROAD"));
    assert_eq!(second_search(&p, &[]), Some("NOON BELL ROAD"));
    // Of the second search only the file's anime counts.
    let bell = hit(23, "Noon Bell Road: Kami Tsuru no Tantei", &["Noon Bell Road: Paper Crane's Detective"]);
    let more = second_hits(&p, vec![hit(80, "Noon Bell Road", &[]), hit(81, "Bell Road", &["Road of Bells"]), bell.clone()]);
    assert_eq!(more, std::slice::from_ref(&bell));
    hits.extend(more);
    let off = Found::NotOnList { media_id: 23, title: bell.title.clone() };
    assert_eq!(from_search(&p, &hits, items), off);
    assert_eq!(from_search_picked(&p, &hits, items, Some(22)), off, "a pick of another season");
    assert_eq!(second_search(&p, &hits), None);
    // It is asked about: the file is named after it.
    assert!(names(&p, &found_media(&bell.title, Some("Noon Bell Road: Paper Crane's Detective"), &[])));
    assert!(!names(&p, &found_media("Kami Tsuru no Tantei", Some("Paper Crane's Detective"), &[])));
}

#[test]
fn a_second_search_only_when_there_is_more_to_ask() {
    let hits = [hit(21, "Kami Tsuru no Tantei", &["Paper Crane's Detective"])];
    let second = |f: &str, hits: &[SearchHit]| second_search(&parse(&format!("/v/{f}")).unwrap(), hits).map(str::to_string);
    let file = "Paper.Cranes.Detective.S04E02.A.Quiet.Morning.1080p.WEB.mkv";
    assert_eq!(second(file, &hits).as_deref(), Some("A Quiet Morning"));
    assert_eq!(second(file, &[hits[0].clone(), hit(90, "Kami Tsuru no Tantei 4th Season", &[])]), None, "a hit names season 4");
    for f in ["Paper.Cranes.Detective.S04E02.1080p.WEB.mkv", "Paper.Cranes.Detective.S04E02.Morning.1080p.WEB.mkv", "Paper.Cranes.Detective.S01E02.A.Quiet.Morning.1080p.WEB.mkv", "Paper Cranes Detective - 02 - A Quiet Morning.mkv"] {
        assert_eq!(second(f, &hits), None, "{f}");
    }
}

#[test]
fn the_season_is_kept_for_its_other_files() {
    let items = detective();
    let rel = Relations::default();
    let answer = |file: &str, cached: &Cached| {
        let p = parse(file).unwrap();
        on_list(&p, &items, cached, &rel).and_then(|f| season_answer(&p, &f, cached, &items))
    };
    let was = |id: u32, source: &str| Some((id, source.to_string(), String::new()));
    assert_eq!(answer(BELL, &None), Some(23));
    assert_eq!(answer(BELL, &was(22, "search")), Some(23), "a search's guess from before gives way");
    assert_eq!(answer(BELL, &was(23, FROM_SEASON)), None, "kept already");
    assert_eq!(answer(BELL, &picked(23)), None);
    assert_eq!(answer(BELL, &picked(22)), None, "the user's pick is never replaced");
    assert_eq!(answer("/v/Paper Cranes Detective - 03.mkv", &None), None);
    assert_eq!(answer("/v/Paper Cranes Detective S01E03 Noon Bell Road.mkv", &None), None);
}
