//! Recognition: file name → anime on the user's list, and the episode.
//!
//! 1. Parse the file name with anitomy (the `anitomy-ng` port, MPL-2.0). Without a title in the
//!    name, the folder's name gives it, unless it only says where files are kept ("Downloads", a
//!    home folder, a drive's top folder): then there is no title.
//! 2. The cache, per title and season: the user's own pick ("Wrong anime…") or "not an anime"
//!    wins. A pick of another season than the one the file names gives way: to that season on
//!    the list ([`on_list`]), else to a search hit naming it ([`from_search_picked`]).
//! 3. The user's list: every title (main, English, Japanese, synonyms), normalised, with the
//!    season split off ("2nd Season", "Second Season", "Season 2", "第2期", "S2", "II"). The same
//!    title and season is a sure match, also when the file's title is the start of the list's
//!    ("Yakusou S03" for "Yakusou no Sasayaki 3rd Season"). Another season never matches; a
//!    close title (letter pairs, Sørensen–Dice) is unsure and asks.
//!    A season may be named by words and not by its number: "Yakusou - S03E01 - The Glass Harbor"
//!    is "Yakusou: The Glass Harbor", though nothing there says season 3 ([`by_subtitle`]).
//! 4. Nothing on the list: one service search, cached for 30 days, and a second one for the
//!    words after the episode number when the first names neither them nor the season
//!    ([`second_search`]). A hit on the list is unsure; a hit elsewhere is shown as "not on your
//!    list", and asked about when the file is named after it ([`names`]).
//!
//! 5. anime-relations ([`redirect`], [`relations`]): an episode numbered on past a season's end
//!    ("Season 2 - 15") moves to the anime it belongs to ("2nd Season Part 2", episode 2), as in
//!    Taiga.
//! 6. With no rule, the franchise's chain ([`chain`]): an episode past the entry's count numbered
//!    from the first season ("Show - 22" with Part 1 of 13) moves to the entry it falls in
//!    ("Part 2", episode 9). `Parsed::overall` keeps the file's number.
//!
//! [`offer`] then says which episode to offer, if any (never at or below the progress, unless
//! rewatching).

pub mod chain;
pub mod relations;

use anitomy_ng::{ElementKind, Options};
use relations::Relations;

use crate::service::SearchHit;
use crate::{ListItem, Media};

/// What the file name says.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Parsed {
    /// The file's name (no folder).
    pub file_name: String,
    pub title: String,
    pub episode: Option<u32>,
    pub season: Option<u32>,
    /// What the name says after the episode number: the episode's own title, or the season's
    /// ("S06E01 STEEL HARBOR"). It only ever adds a match ([`by_subtitle`]).
    pub subtitle: Option<String>,
    pub group: Option<String>,
    pub resolution: Option<String>,
    /// The file's own episode number when it counts across seasons ([`chain`]): `episode` is
    /// then the entry's ("Episode 9 of 11 (22 overall)").
    pub overall: Option<u32>,
}

impl Parsed {
    /// The cache key: normalised title and season (`lanterns of kirigaoka#1`).
    pub fn key(&self) -> String {
        let (base, season) = split_season(&normalize(&self.title));
        format!("{base}#{}", self.season.or(season).unwrap_or(1))
    }
}

fn last_number(s: &str) -> Option<u32> {
    // "06", "06v2" (the version is its own element), "01-02" (the last), "12.5" (the whole part:
    // the digits after a decimal point are no number of their own).
    let mut last = None;
    let mut run_start = None;
    for (i, c) in s.char_indices().chain(std::iter::once((s.len(), ' '))) {
        match (c.is_ascii_digit(), run_start) {
            (true, None) => run_start = Some(i),
            (false, Some(st)) => {
                run_start = None;
                let decimals = s[..st].strip_suffix('.').is_some_and(|b| b.ends_with(|c: char| c.is_ascii_digit()));
                if !decimals {
                    last = s[st..i].parse().ok().or(last);
                }
            }
            _ => {}
        }
    }
    last
}

fn parse_name(name: &str) -> Parsed {
    let els = anitomy_ng::parse(name, Options::default());
    let first = |k: ElementKind| els.iter().find(|e| e.kind == k).map(|e| e.value.trim().to_string()).filter(|v| !v.is_empty());
    let episode = els.iter().filter(|e| e.kind == ElementKind::Episode).filter_map(|e| last_number(&e.value)).next_back();
    Parsed {
        file_name: name.to_string(),
        title: first(ElementKind::Title).unwrap_or_default(),
        episode,
        season: first(ElementKind::Season).and_then(|s| last_number(&s)),
        subtitle: first(ElementKind::EpisodeTitle),
        group: first(ElementKind::ReleaseGroup),
        resolution: first(ElementKind::VideoResolution),
        overall: None,
    }
}

/// Parses a path (or a bare file name, or a player's title).
pub fn parse(path: &str) -> Option<Parsed> {
    let p = std::path::Path::new(path);
    let name = p.file_name()?.to_string_lossy().into_owned();
    let mut parsed = parse_name(&name);
    if parsed.title.is_empty() || parsed.title.chars().all(|c| c.is_ascii_digit()) {
        // "06.mkv" in "Lanterns of Kirigaoka/": the folder names the show. A folder that only
        // says where files are kept names nothing: "Downloads/123456.webm" is no anime called
        // "Downloads" (a search found one close to it).
        let dir = p.parent()?;
        let folder = dir.file_name().filter(|_| !home_or_drive(dir)).map(|d| parse_name(&d.to_string_lossy()));
        match folder {
            Some(f) if !f.title.is_empty() && !GENERIC_FOLDERS.contains(&normalize(&f.title).as_str()) => {
                parsed.title = f.title;
                parsed.season = parsed.season.or(f.season);
                parsed.group = parsed.group.or(f.group);
            }
            _ => return None,
        }
    }
    Some(parsed)
}

/// Folder names (normalised) that say where files are kept, not which show they are: the
/// user folders (also as a few languages name them), and the usual places videos are put.
const GENERIC_FOLDERS: &[&str] = &[
    "download", "downloads", "video", "videos", "movie", "movies", "film", "films", "desktop", "documents", "home", "public", "tmp", "temp", "media", "mnt",
    "anime", "animes", "series", "shows", "tv", "tv shows", "torrent", "torrents", "complete", "completed", "incoming", "new folder", "untitled folder",
    "recordings", "screen recordings", "clips", "telegram desktop",
    // Downloads, Videos, Desktop, Documents in other languages.
    "scaricati", "scrivania", "documenti", "téléchargements", "vidéos", "bureau", "schreibtisch", "dokumente", "filme", "descargas", "vídeos",
    "escritorio", "documentos", "películas", "transferências", "filmes", "área de trabalho", "bureaublad", "documenten", "pobrane", "wideo",
    "pulpit", "dokumenty", "загрузки", "видео", "рабочий стол", "документы", "ダウンロード", "ビデオ", "動画", "デスクトップ", "ドキュメント", "下载", "视频",
    "桌面", "文档", "다운로드", "비디오", "바탕화면", "문서",
];

/// A home folder (`/home/<user>`, `/Users/<user>`, `C:\Users\<user>`) or a drive's top folder
/// (`/mnt/<drive>`, `/media/<drive>`, `/Volumes/<drive>`, `/run/media/<user>/<drive>`): named
/// after a person or a disk, not a show.
fn home_or_drive(dir: &std::path::Path) -> bool {
    // `d` is `/<name>` (or `C:\<name>`), with `name` one of `names`.
    let top = |d: Option<&std::path::Path>, names: &[&str]| {
        d.is_some_and(|d| d.parent().is_some_and(|r| r.parent().is_none()) && d.file_name().is_some_and(|n| names.contains(&n.to_string_lossy().to_lowercase().as_str())))
    };
    let parent = dir.parent();
    top(parent, &["home", "users", "mnt", "media", "volumes"]) || parent.and_then(std::path::Path::parent).is_some_and(|g| g == std::path::Path::new("/run/media"))
}

/// Lower case, letters and digits only, single spaces.
pub fn normalize(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars().flat_map(char::to_lowercase) {
        if c.is_alphanumeric() {
            out.push(c);
        } else if !out.ends_with(' ') && !out.is_empty() {
            // "Re:Zero" and "Re Zero" read the same; an apostrophe joins ("Kirigaoka's").
            if c != '\'' && c != '\u{2019}' {
                out.push(' ');
            }
        }
    }
    out.trim_end().to_string()
}

fn ordinal(w: &str) -> Option<u32> {
    let digits = w.strip_suffix("st").or_else(|| w.strip_suffix("nd")).or_else(|| w.strip_suffix("rd")).or_else(|| w.strip_suffix("th"))?;
    digits.parse().ok()
}

fn roman(w: &str) -> Option<u32> {
    match w {
        "ii" => Some(2),
        "iii" => Some(3),
        "iv" => Some(4),
        "v" => Some(5),
        "vi" => Some(6),
        _ => None,
    }
}

fn ordinal_word(w: &str) -> Option<u32> {
    ordinal(w).or(match w {
        "second" => Some(2),
        "third" => Some(3),
        "fourth" => Some(4),
        "fifth" => Some(5),
        "sixth" => Some(6),
        _ => None,
    })
}

/// "第3期" (Japanese "3rd period"), alone or at the end of a word: (what comes before it, 3).
fn ki(w: &str) -> Option<(&str, u32)> {
    let inner = w.strip_suffix('期')?;
    let at = inner.rfind('第')?;
    let n = inner[at + '第'.len_utf8()..].parse().ok()?;
    Some((&inner[..at], n))
}

/// Splits a season marker off a normalised title: "2nd season", "second season", "season 2",
/// "第2期" (also before a subtitle: "x 2nd season the sky" is "x the sky", season 2), or "s2"
/// and "ii" at the end.
pub fn split_season(norm: &str) -> (String, Option<u32>) {
    let words: Vec<&str> = norm.split(' ').collect();
    let n = words.len();
    let before = |k: usize, season: u32| (words[..k].join(" "), Some(season));
    // Only the marker goes: "x 2nd season part 2" is "x part 2", season 2 (not "x").
    let without = |from: usize, to: usize, season: u32| (words[..from].iter().chain(&words[to..]).copied().collect::<Vec<_>>().join(" "), Some(season));
    // The last marker after the first word wins.
    for i in (1..n).rev() {
        if words[i] == "season" {
            if i + 1 < n
                && let Ok(s) = words[i + 1].parse()
            {
                return without(i, i + 2, s);
            }
            if i >= 2
                && let Some(s) = ordinal_word(words[i - 1])
            {
                return without(i - 1, i + 1, s);
            }
        }
        if let Some((head, s)) = ki(words[i]) {
            let mut rest: Vec<&str> = words[..i].to_vec();
            if !head.is_empty() {
                rest.push(head);
            }
            rest.extend(&words[i + 1..]);
            return (rest.join(" "), Some(s));
        }
    }
    if n == 1
        && let Some((head, s)) = ki(words[0]).filter(|(h, _)| !h.is_empty())
    {
        return (head.to_string(), Some(s));
    }
    if n >= 2 {
        let last = words[n - 1];
        if let Some(s) = last.strip_prefix('s').and_then(|d| d.parse().ok()).filter(|_| last.len() <= 3) {
            return before(n - 1, s);
        }
        if let Some(s) = roman(last) {
            return before(n - 1, s);
        }
    }
    (norm.to_string(), None)
}

/// Sørensen–Dice over letter pairs (spaces dropped): 1.0 the same, 0.0 nothing shared.
pub fn similarity(a: &str, b: &str) -> f32 {
    let pairs = |s: &str| -> Vec<(char, char)> {
        let c: Vec<char> = s.chars().filter(|c| *c != ' ').collect();
        c.windows(2).map(|w| (w[0], w[1])).collect()
    };
    let (pa, mut pb) = (pairs(a), pairs(b));
    if pa.is_empty() || pb.is_empty() {
        return if a == b { 1.0 } else { 0.0 };
    }
    let total = pa.len() + pb.len();
    let mut shared = 0;
    for p in &pa {
        if let Some(i) = pb.iter().position(|q| q == p) {
            pb.swap_remove(i);
            shared += 1;
        }
    }
    2.0 * shared as f32 / total as f32
}

/// Close enough to ask.
pub const UNSURE_AT: f32 = 0.75;

/// One anime on the list and how well it matches.
#[derive(Clone, Debug, PartialEq)]
pub struct Candidate {
    pub media_id: u32,
    pub title: String,
    pub score: f32,
}

/// The season the file names, in its name ("S03E07") or its title ("2nd Season"). `None`: it
/// names none (season 1 then, for matching).
pub fn file_season(p: &Parsed) -> Option<u32> {
    p.season.or(split_season(&normalize(&p.title)).1)
}

/// The seasons an anime's titles name: one title is enough ("Yakusou no Sasayaki: Kouhen" with
/// the English "… Season 3" is season 3). None named: season 1.
fn seasons_of<'a>(titles: impl Iterator<Item = &'a str>) -> Vec<u32> {
    let mut v: Vec<u32> = titles.filter_map(|t| split_season(&normalize(t)).1).collect();
    if v.is_empty() {
        v.push(1);
    }
    v
}

/// The file names a season and the entry is another season: "S03E07" against "Yakusou no
/// Sasayaki" (season 1). Not when the file names the entry by its subtitle.
pub fn season_conflict(p: &Parsed, item: &ListItem) -> bool {
    file_season(p).is_some_and(|s| !seasons_of(item.media.all_titles()).contains(&s)) && !by_subtitle(p, item.media.all_titles())
}

/// The words of a normalised subtitle that name a season: "part 7 steel harbor" is "steel
/// harbor". `None` for what any series may have: one word ("final", "movie"), or a season or
/// part number alone ("part 2", "2nd season").
fn season_name(norm: &str) -> Option<&str> {
    let name = match norm.strip_prefix("part ") {
        Some(rest) => rest.split_once(' ').filter(|(n, _)| n.parse::<u32>().is_ok() || roman(n).is_some())?.1,
        None => norm,
    };
    (name.contains(' ') && split_season(name).1.is_none()).then_some(name)
}

/// The file's subtitle, normalised, when it may name a season.
pub fn subtitle(p: &Parsed) -> Option<String> {
    season_name(&normalize(p.subtitle.as_deref()?)).map(str::to_string)
}

/// What a normalised title adds to the series' `base`, before or after it: "steel harbor" for
/// "yakusou part 7 steel harbor" and for "steel harbor yakusou".
fn added<'a>(base: &str, title: &'a str) -> Option<&'a str> {
    let after = title.strip_prefix(base).and_then(|r| r.strip_prefix(' '));
    let before = || title.strip_suffix(base).and_then(|r| r.strip_suffix(' '));
    after.or_else(before).and_then(season_name)
}

/// Whether one of these titles of an anime is the file's title and subtitle together, whole:
/// "Yakusou - S06E01 - Steel Harbor" is "Yakusou Part 6: Steel Harbor" and "Steel Harbor:
/// Yakusou". An episode's own title is no anime's, so it matches nothing. An anime whose titles
/// give it a number, and not the file's, is another season all the same.
pub fn by_subtitle<'a>(p: &Parsed, titles: impl Iterator<Item = &'a str> + Clone) -> bool {
    Wanted::of(p).by_subtitle(titles)
}

/// The subtitles the list has for the file's series ([`subtitle`] of a file may be one of them).
/// For many files of one series: only a file with one of these is worth matching on its own.
pub fn subtitles_on_list(p: &Parsed, items: &[ListItem]) -> std::collections::HashSet<String> {
    let base = split_season(&normalize(&p.title)).0;
    items.iter().flat_map(|it| it.media.all_titles()).filter_map(|t| added(&base, &normalize(t)).map(str::to_string)).collect()
}

/// The shortest base title a prefix match accepts ("Yaku" is too short to mean a series).
const PREFIX_MIN: usize = 4;
/// A prefix match in the file's season: sure when alone, below a whole title's 1.0.
const PREFIX_SURE: f32 = 0.99;

/// The file's title and subtitle together: surer than the start of a title, below the whole
/// title in the file's season.
const SUBTITLE_SURE: f32 = 0.995;

/// A prefix match when the file names no season.
const PREFIX_ASK: f32 = 0.9;

/// The file's title and season, ready to score anime against.
struct Wanted {
    base: String,
    prefix: String,
    /// The season the file names.
    named: Option<u32>,
    season: u32,
    subtitle: Option<String>,
}

impl Wanted {
    fn of(p: &Parsed) -> Wanted {
        let (base, _) = split_season(&normalize(&p.title));
        let named = file_season(p);
        Wanted { prefix: format!("{base} "), base, named, season: named.unwrap_or(1), subtitle: subtitle(p) }
    }

    fn by_subtitle<'a>(&self, titles: impl Iterator<Item = &'a str> + Clone) -> bool {
        let Some(wanted) = self.subtitle.as_deref() else { return false };
        let numbers = || titles.clone().filter_map(|t| split_season(&normalize(t)).1).collect::<Vec<_>>();
        titles.clone().any(|t| added(&self.base, &normalize(t)) == Some(wanted))
            && self.named.is_none_or(|s| {
                let n = numbers();
                n.is_empty() || n.contains(&s)
            })
    }

    /// How well an anime's titles match, 0 to 1: the best of them ([`candidates`] has the rules).
    fn score(&self, media: &Media) -> f32 {
        let in_season = seasons_of(media.all_titles()).contains(&self.season);
        let least = if self.by_subtitle(media.all_titles()) { SUBTITLE_SURE } else { 0.0 };
        media
            .all_titles()
            .map(|t| {
                let (b, s) = split_season(&normalize(t));
                let same_season = s.unwrap_or(1) == self.season;
                if b == self.base {
                    if same_season { 1.0 } else { 0.0 }
                } else if self.base.chars().count() >= PREFIX_MIN && b.starts_with(&self.prefix) {
                    // The series by its start; its season from any of its titles.
                    match (in_season, self.named) {
                        (false, _) => 0.0,
                        (true, Some(_)) => PREFIX_SURE,
                        (true, None) => PREFIX_ASK,
                    }
                } else {
                    // "Lanterns of Kirigaoka Season 2" as one title still counts.
                    let whole = normalize(t);
                    if self.season > 1 && whole == format!("{} {}", self.base, self.season) {
                        return PREFIX_ASK;
                    }
                    similarity(&b, &self.base) * if same_season { 1.0 } else { 0.6 }
                }
            })
            .fold(least, f32::max)
    }
}

/// Whether the file reads as `media`, an anime a search answered with that isn't on the list:
/// only then does Kotora ask to add it. A search has a nearest anime for any file name
/// ("downloads" finds "Downloader"), so the title must be the file's own; a file with an episode
/// number may also name the series by its start ("Yakusou - 05"), or be a letter off.
pub fn names(p: &Parsed, media: &Media) -> bool {
    let score = Wanted::of(p).score(media);
    score >= 1.0 || (p.episode.is_some() && score >= PREFIX_ASK)
}

/// Every list entry scored against the parsed title, best first (only those above 0.3). A
/// file's title that a list title starts with ("Yakusou" for "Yakusou no Sasayaki 3rd Season")
/// counts as the same series: the season then decides (sure when the file names the season).
/// The title and subtitle together are the anime's whole title, whatever the season's number.
/// Another season of the same title scores 0. Equal scores: the entry being watched first.
pub fn candidates(p: &Parsed, items: &[ListItem]) -> Vec<Candidate> {
    let wanted = Wanted::of(p);
    let mut out: Vec<(Candidate, bool)> = items
        .iter()
        .map(|it| {
            let score = wanted.score(&it.media);
            let watching = it.rewatching || it.status == crate::Status::Watching;
            (Candidate { media_id: it.media.id, title: it.media.title.clone(), score }, watching)
        })
        .filter(|(c, _)| c.score > 0.3)
        .collect();
    out.sort_by(|(a, aw), (b, bw)| b.score.total_cmp(&a.score).then(bw.cmp(aw)));
    out.into_iter().map(|(c, _)| c).collect()
}

/// What recognition found.
#[derive(Clone, Debug, PartialEq)]
pub enum Found {
    /// On the user's list. `sure`: the same title and season, or the user's pick.
    List { media_id: u32, sure: bool, why: String },
    /// A search found it, but it is not on the list.
    NotOnList { media_id: u32, title: String },
    /// The user said this file is not an anime.
    Ignored,
    Nothing,
}

/// The cache's answer for a key: (media id, source, title).
pub type Cached = Option<(u32, String, String)>;

/// Steps 2 and 3. `None`: nothing on the list; the caller may search (step 4). `rel` only keeps
/// an episode past the count sure when a relation explains it ([`redirect`] moves it after).
///
/// The user's pick wins, except when the file names a season the picked entry isn't: a pick of
/// season 1 never takes "S03E07". The list's match for that season answers then, and with none
/// `None`: the caller searches, and [`from_search_picked`] keeps the pick only when the search
/// finds nothing naming the file's season. (Picks are kept per title and season, `Parsed::key`,
/// so this only undoes a wrong pick for this very season.)
pub fn on_list(p: &Parsed, items: &[ListItem], cached: &Cached, rel: &Relations) -> Option<Found> {
    let c = candidates(p, items);
    let mut passed_over = None;
    if let Some((id, source, _)) = cached {
        match source.as_str() {
            "ignore" => return Some(Found::Ignored),
            "user" => {
                if let Some(it) = items.iter().find(|it| it.media.id == *id) {
                    if !season_conflict(p, it) {
                        return Some(Found::List { media_id: *id, sure: true, why: "you picked it".into() });
                    }
                    passed_over = Some((it.media.id, it.media.title.clone()));
                }
            }
            _ => {}
        }
    }
    // The passed-over pick itself is no answer.
    let best = c.first().filter(|b| b.score >= UNSURE_AT && passed_over.as_ref().is_none_or(|(id, _)| *id != b.media_id))?;
    let ties = c.iter().filter(|x| x.score >= best.score).count();
    let mut sure = best.score >= PREFIX_SURE && ties == 1;
    let named = file_season(p).filter(|s| *s > 1);
    let subtitled = best.score < 1.0 && items.iter().any(|it| it.media.id == best.media_id && by_subtitle(p, it.media.all_titles()));
    let mut why = match (sure, named) {
        (true, _) if subtitled => format!("the title and \u{201c}{}\u{201d} match your list", p.subtitle.as_deref().unwrap_or_default()),
        (true, Some(s)) if best.score < 1.0 => format!("season {s} of a title in your list that starts with \u{201c}{}\u{201d}", p.title),
        (true, Some(s)) => format!("the title and season {s} match your list"),
        (true, None) => "same title in your list".to_string(),
        (false, _) if ties > 1 && best.score >= PREFIX_SURE => format!("{ties} titles in your list match"),
        (false, _) => format!("close to a title in your list ({:.0}%)", best.score * 100.0),
    };
    if let Some((_, t)) = passed_over {
        why = format!("{why}; your earlier pick, {t}, is another season");
    }
    // An episode past the count: a different season or numbering, so ask. Unless the
    // franchise's chain places it ([`redirect`] moves it): sure then for a title that matches
    // by its start or whole, when every count on the way is known.
    let item = items.iter().find(|it| it.media.id == best.media_id)?;
    let no_rule = |ep| rel.redirect(best.media_id, ep).is_none();
    match p.episode.filter(|ep| no_rule(*ep)).and_then(|ep| absolute(p, best.media_id, ep, rel)) {
        Some(a) if a.sure => {
            let tied_in_chain = c.iter().filter(|x| x.score >= best.score).all(|x| x.media_id == best.media_id || x.media_id == a.to);
            if best.score >= CHAIN_SURE && (ties == 1 || tied_in_chain) {
                sure = true;
            }
        }
        Some(_) => sure = false,
        None => {
            if let (Some(ep), Some(n)) = (p.episode, item.media.episodes)
                && ep > n
                && no_rule(ep)
            {
                sure = false;
                why = format!("episode {ep} is past its {n}");
            }
        }
    }
    Some(Found::List { media_id: best.media_id, sure, why })
}

/// Whose answer to keep for the other files of the season, when [`on_list`] knew this one by its
/// subtitle: the next episode may have a title of its own there, and nothing else that says which
/// season it is. The user's own pick stays.
pub fn season_answer(p: &Parsed, found: &Found, cached: &Cached, items: &[ListItem]) -> Option<u32> {
    let Found::List { media_id, sure: true, .. } = found else { return None };
    let known = cached.as_ref().is_some_and(|(id, source, _)| source == "user" || (source == FROM_SEASON && id == media_id));
    let it = items.iter().find(|it| it.media.id == *media_id)?;
    (!known && file_season(p).is_some_and(|s| s > 1) && by_subtitle(p, it.media.all_titles())).then_some(*media_id)
}

/// The source of a cached [`season_answer`].
pub const FROM_SEASON: &str = "season";

fn hit_titles(h: &SearchHit) -> impl Iterator<Item = &str> + Clone {
    std::iter::once(h.title.as_str()).chain(h.other_titles.iter().map(String::as_str))
}

/// What to search next when the search for the title answered `hits`: the file's subtitle, for a
/// season past the first that no hit names. By itself, as AniList finds nothing for a title and a
/// subtitle that aren't written its way. Only hits that are [`by_subtitle`] count then: an
/// episode's own title finds anything.
pub fn second_search<'a>(p: &'a Parsed, hits: &[SearchHit]) -> Option<&'a str> {
    let wanted = Wanted::of(p);
    let season = wanted.named.filter(|s| *s > 1 && wanted.subtitle.is_some())?;
    let named = hits.iter().any(|h| seasons_of(hit_titles(h)).contains(&season) || wanted.by_subtitle(hit_titles(h)));
    if named { None } else { p.subtitle.as_deref() }
}

/// The hits of the [`second_search`] that are the file's anime.
pub fn second_hits(p: &Parsed, hits: Vec<SearchHit>) -> Vec<SearchHit> {
    let wanted = Wanted::of(p);
    hits.into_iter().filter(|h| wanted.by_subtitle(hit_titles(h))).collect()
}

/// Step 4: the search's hits against the list. A hit on the list of another season than the
/// file's comes last: a hit off the list that names the file's season is the better answer.
pub fn from_search(p: &Parsed, hits: &[SearchHit], items: &[ListItem]) -> Found {
    from_search_picked(p, hits, items, None)
}

/// As [`from_search`], with the user's pick that [`on_list`] passed over (another season than
/// the file's): a hit naming the file's season, by its subtitle or its number, beats it; with
/// none, the pick stands.
pub fn from_search_picked(p: &Parsed, hits: &[SearchHit], items: &[ListItem], pick: Option<u32>) -> Found {
    let on_list = |h: &SearchHit| items.iter().find(|it| it.media.id == h.id);
    let mut other_season = None;
    for h in hits {
        if let Some(it) = on_list(h) {
            if !season_conflict(p, it) {
                return Found::List { media_id: h.id, sure: false, why: "found by a MyAnimeList search".into() };
            }
            other_season = other_season.or(Some(h.id));
        }
    }
    let off: Vec<&SearchHit> = hits.iter().filter(|h| on_list(h).is_none()).collect();
    let subtitled = off.iter().find(|h| by_subtitle(p, hit_titles(h)));
    let names_season = |h: &&&SearchHit| file_season(p).is_some_and(|s| seasons_of(hit_titles(h)).contains(&s));
    if let Some(h) = subtitled.or_else(|| off.iter().find(names_season)) {
        return Found::NotOnList { media_id: h.id, title: h.title.clone() };
    }
    if let Some(id) = pick.filter(|id| items.iter().any(|it| it.media.id == *id)) {
        return Found::List { media_id: id, sure: true, why: "you picked it".into() };
    }
    if let Some(id) = other_season {
        let s = file_season(p).unwrap_or(1);
        return Found::List { media_id: id, sure: false, why: format!("found by a MyAnimeList search, but the file says season {s}") };
    }
    match off.first() {
        Some(h) => Found::NotOnList { media_id: h.id, title: h.title.clone() },
        None => Found::Nothing,
    }
}


/// The destination's title said shortly: what it adds to the source's title ("Part 2"), or all
/// of it.
fn short_title<'a>(from: &str, to: &'a str) -> &'a str {
    match to.strip_prefix(from).and_then(|rest| rest.strip_prefix(' ')) {
        Some(rest) if !rest.trim().is_empty() => rest.trim(),
        _ => to,
    }
}

/// A title match good enough for a chain that places the episode to make it sure: the whole
/// title, or the series by its start ("Show" for "Show Part 2").
const CHAIN_SURE: f32 = 0.9;

/// Step 6's lookup: where episode `ep` of `media_id` lands in the kept chain. A file that names
/// a season > 1 numbers on from that season, not from the first.
fn absolute(p: &Parsed, media_id: u32, ep: u32, rel: &Relations) -> Option<chain::Absolute> {
    rel.chains.absolute(media_id, ep, rel.anilist, file_season(p).is_some_and(|s| s > 1))
}

/// The list entry (active service's id) whose chain the app should fetch for this file: the
/// match is on the list, the file's episode is past its count (or past the next airing one), no
/// anime-relations rule moves it, and the kept chain can't place it yet. `None`: nothing to ask.
pub fn chain_wanted(found: &Found, file_episode: Option<u32>, items: &[ListItem], rel: &Relations) -> Option<u32> {
    let Found::List { media_id, .. } = found else { return None };
    let ep = file_episode?;
    let m = &items.iter().find(|it| it.media.id == *media_id)?.media;
    let past = match (m.episodes, m.next_airing) {
        (Some(n), _) => ep > n,
        (None, Some(next)) => ep > next.episode,
        (None, None) => false,
    };
    (past && rel.redirect(*media_id, ep).is_none()).then_some(*media_id)
}

/// Step 5: anime-relations. When a rule moves the parsed episode of the found anime, the
/// destination and its episode replace them (`parsed.episode` too, so the offer follows) and
/// `why` says so: "episode 15 of Re:Zero … 2nd Season is episode 2 of Part 2". A destination on
/// the list is a list match (as sure as the source's); one not on the list is
/// [`Found::NotOnList`]. Applied once (no chains), like Taiga.
pub fn redirect(found: Found, parsed: &mut Parsed, items: &[ListItem], rel: &Relations) -> Found {
    let Some(ep) = parsed.episode else { return found };
    let (from, sure, why_before, title_before) = match &found {
        Found::List { media_id, sure, why } => (*media_id, *sure, Some(why.as_str()), None),
        Found::NotOnList { media_id, title } => (*media_id, false, None, Some(title.as_str())),
        _ => return found,
    };
    let Some(r) = rel.redirect(from, ep) else { return by_chain(found, parsed, items, rel) };
    let title_of = |id: u32| items.iter().find(|it| it.media.id == id).map(|it| it.media.title.clone());
    let from_title = title_of(from).or(title_before.map(str::to_string)).or(r.from_title.clone()).unwrap_or_else(|| "this anime".into());
    let to_item = items.iter().find(|it| it.media.id == r.to);
    let to_title = title_of(r.to).or(r.to_title.clone()).unwrap_or_else(|| format!("MyAnimeList anime {}", r.to));
    let because = if r.to == from {
        format!("episode {ep} of {from_title} is its episode {} (numbered on from the season before)", r.episode)
    } else {
        format!("episode {ep} of {from_title} is episode {} of {}", r.episode, short_title(&from_title, &to_title))
    };
    parsed.episode = Some(r.episode);
    match to_item {
        Some(_) => {
            // "same title in your list" was about the source; keep a user's pick.
            let why = match why_before {
                Some(w) if w == "you picked it" => format!("{w}; {because}"),
                _ => because,
            };
            Found::List { media_id: r.to, sure, why }
        }
        None => Found::NotOnList { media_id: r.to, title: to_title },
    }
}

/// Step 6: with no anime-relations rule, the franchise's chain moves an episode past the
/// entry's count to the entry it falls in ("Show - 22": Part 1 has 13, so Part 2 episode 9).
/// `parsed.episode` becomes the entry's and `parsed.overall` keeps the file's; `why` says so. As
/// sure as before, and never surer than the chain.
fn by_chain(found: Found, parsed: &mut Parsed, items: &[ListItem], rel: &Relations) -> Found {
    let Some(ep) = parsed.episode else { return found };
    let (from, sure, why_before, title_before) = match &found {
        Found::List { media_id, sure, why } => (*media_id, *sure, Some(why.clone()), None),
        Found::NotOnList { media_id, title } => (*media_id, false, None, Some(title.clone())),
        _ => return found,
    };
    let Some(a) = absolute(parsed, from, ep, rel) else { return found };
    let title_of = |id: u32| items.iter().find(|it| it.media.id == id).map(|it| it.media.title.clone());
    let from_title = title_of(from).or(title_before).unwrap_or_else(|| "this anime".into());
    let to_title = title_of(a.to).unwrap_or_else(|| a.to_title.clone());
    // "Part 2": what the destination adds to the matched title, else to the first season's.
    let by_match = short_title(&from_title, &to_title);
    let to_short = if a.to != from && by_match != to_title { by_match } else { short_title(&a.first_title, &a.to_title) };
    let mut because = if a.from_match {
        format!("episode {ep} of {from_title} is episode {} of {to_short} (numbered on from season to season)", a.episode)
    } else {
        format!("mapped from absolute numbering: episode {ep} overall is episode {} of {to_short}", a.episode)
    };
    if !a.sure {
        because.push_str(if a.count_unknown { ", but its episode count isn't known yet" } else { ", but it hasn't aired that far yet" });
    }
    parsed.episode = Some(a.episode);
    parsed.overall = Some(ep);
    if items.iter().any(|it| it.media.id == a.to) {
        let why = match why_before {
            // Keep a user's pick, and what made a title match unsure ("close to a title").
            Some(w) if w.starts_with("you picked it") || (!sure && !w.starts_with("episode ")) => format!("{w}; {because}"),
            _ => because,
        };
        Found::List { media_id: a.to, sure: sure && a.sure, why }
    } else {
        Found::NotOnList { media_id: a.to, title: to_title }
    }
}

/// The episode to offer for `item`, if any. A one-episode show (a movie) with no number in the
/// name is episode 1. Never an episode at or below the progress, unless rewatching; never past
/// the count.
pub fn offer(item: &ListItem, episode: Option<u32>) -> Option<u32> {
    let ep = episode.or((item.media.episodes == Some(1)).then_some(1))?;
    if ep == 0 || item.media.episodes.is_some_and(|n| ep > n) {
        return None;
    }
    if ep <= item.progress && !item.rewatching {
        return None;
    }
    Some(ep)
}

/// The episodes a record of `episode` would skip (the first and the last), when it is two or more
/// ahead of the progress: "Update automatically" asks then instead of recording.
pub fn skipped(progress: u32, episode: u32) -> Option<(u32, u32)> {
    (episode > progress.saturating_add(1)).then(|| (progress + 1, episode - 1))
}

/// What a skip says in words: "episode 7" or "episodes 7\u{2013}9" (`noun` is "episode", "chapter" or "volume").
pub fn skipped_text(noun: &str, (a, b): (u32, u32)) -> String {
    if a == b { format!("{noun} {a}") } else { format!("{noun}s {a}\u{2013}{b}") }
}

#[cfg(test)]
mod tests;

