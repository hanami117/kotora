//! The control protocol between a running Kotora and `kot`, its command line.
//!
//! The app listens on a Unix stream socket ([`socket_path`]). `kot` connects, writes one
//! [`Request`] per line as JSON, and reads one [`Reply`] per line back. A connection may carry any
//! number of requests; they are answered in order. The same socket gives single instance: a second
//! `kotora` finds the first one here, sends [`Request::Show`] and exits.
//!
//! Both sides use this crate, so they can't drift apart: the app calls [`serve`] with a handler,
//! `kot` uses [`Client`]. Adapted from Uzumaki's `ctl/src/lib.rs`.
//!
//! Compatibility rule: new fields are `#[serde(default)]` (and skipped when empty where that keeps
//! old bytes), so an old `kot` reads a new app and a new `kot` reads an old app. A request an app
//! doesn't know is answered with "bad request".

use std::io::{self, BufRead, BufReader, Write};
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
#[cfg(unix)]
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use serde::{Deserialize, Serialize};

#[cfg(windows)]
mod pipe;

/// One connection: a Unix stream socket, or a named pipe on Windows.
#[cfg(unix)]
type Stream = UnixStream;
#[cfg(windows)]
type Stream = std::fs::File;

/// The build number: a whole number that goes up with every package built from the same version.
/// Its one source is the `BUILD` file at the top of the repo; the packaging scripts read it too.
/// 0.1.0 is build 1.
pub const BUILD: u32 = parse_build(include_str!("../../BUILD"));

/// `BUILD`'s number, at compile time: digits, optional spaces and newlines around them, above 0.
/// Anything else stops the build.
const fn parse_build(s: &str) -> u32 {
    let b = s.as_bytes();
    let (mut i, mut n, mut digits) = (0, 0u32, 0);
    while i < b.len() {
        match b[i] {
            b'0'..=b'9' if digits == 0 || i == 0 || b[i - 1].is_ascii_digit() => {
                n = match n.checked_mul(10) {
                    Some(m) => m + (b[i] - b'0') as u32,
                    None => panic!("BUILD is too large"),
                };
                digits += 1;
            }
            b' ' | b'\t' | b'\n' | b'\r' => {}
            _ => panic!("BUILD must hold one whole number"),
        }
        i += 1;
    }
    assert!(digits > 0 && n > 0, "BUILD must hold a number above 0");
    n
}

/// The version and build as `--version` prints them: `0.1.0 (build 1)`, plus the dev suffix.
pub fn version_line() -> String {
    format!("{} (build {BUILD}){}", env!("CARGO_PKG_VERSION"), dev_suffix())
}

/// What `build.rs` found in git: the branch, short hash, whether the tree has changes, and whether
/// HEAD is exactly the release tag for this version and build.
#[derive(Debug, PartialEq)]
pub struct GitFacts<'a> {
    pub branch: &'a str,
    pub hash: &'a str,
    pub dirty: bool,
    pub at_release_tag: bool,
}

/// The text a dev build adds after the version, for display only. Empty without git facts
/// (tarball, AUR source build) and for a clean checkout of the release tag. Otherwise
/// ` · main 20c1fe9`, with ` dirty` if the tree has changes.
pub fn git_suffix(facts: Option<GitFacts>) -> String {
    match facts {
        Some(f) if !(f.at_release_tag && !f.dirty) => {
            format!(" \u{b7} {} {}{}", f.branch, f.hash, if f.dirty { " dirty" } else { "" })
        }
        _ => String::new(),
    }
}

/// `build.rs`'s `KOTORA_GIT` (tab separated, or empty), as facts.
fn parse_facts(s: &str) -> Option<GitFacts<'_>> {
    let mut p = s.split('\t');
    let (branch, hash, dirty, tag) = (p.next()?, p.next()?, p.next()?, p.next()?);
    (!branch.is_empty() && !hash.is_empty()).then_some(GitFacts { branch, hash, dirty: dirty == "1", at_release_tag: tag == "1" })
}

/// [`git_suffix`] for this build.
pub fn dev_suffix() -> String {
    git_suffix(parse_facts(env!("KOTORA_GIT")))
}

// --------------------------------------------------------------------------------------- paths

/// `$KOTORA_CTL_SOCKET`, else `<runtime dir>/kotora.sock` (see [`runtime_dir`]). On Windows it is
/// a named pipe: `\\.\pipe\io.github.hanami117.kotora-<user SID>`.
pub fn socket_path() -> PathBuf {
    if let Some(p) = std::env::var_os("KOTORA_CTL_SOCKET").filter(|v| !v.is_empty()) {
        return PathBuf::from(p);
    }
    #[cfg(windows)]
    return pipe::default_path();
    #[cfg(unix)]
    runtime_dir().join("kotora.sock")
}

/// Linux: `$XDG_RUNTIME_DIR`, else `/tmp/kotora-<uid>`.
#[cfg(all(unix, not(target_os = "macos")))]
pub fn runtime_dir() -> PathBuf {
    std::env::var_os("XDG_RUNTIME_DIR")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::temp_dir().join(format!("kotora-{}", uid())))
}

/// macOS: `kotora-<uid>` in the per-user temp folder (`/var/folders/…/T/`), asked from the system
/// instead of read from `$TMPDIR`: an ssh login doesn't set `$TMPDIR` (it comes with the GUI
/// login), and the app started from the Dock and `kot` over ssh must find the same socket.
#[cfg(target_os = "macos")]
pub fn runtime_dir() -> PathBuf {
    darwin_user_temp_dir().unwrap_or_else(std::env::temp_dir).join(format!("kotora-{}", uid()))
}

#[cfg(target_os = "macos")]
fn darwin_user_temp_dir() -> Option<PathBuf> {
    use std::os::unix::ffi::OsStrExt;
    let mut buf = vec![0u8; 1024];
    // SAFETY: `buf` is writable for `buf.len()` bytes; confstr writes at most that many,
    // NUL included, and returns the size it needs (NUL included), or 0 on failure.
    let n = unsafe { libc::confstr(libc::_CS_DARWIN_USER_TEMP_DIR, buf.as_mut_ptr().cast(), buf.len()) };
    if n <= 1 || n > buf.len() {
        return None;
    }
    buf.truncate(n - 1);
    Some(PathBuf::from(std::ffi::OsStr::from_bytes(&buf)))
}

#[cfg(unix)]
fn uid() -> u32 {
    // SAFETY: getuid has no preconditions and can't fail.
    unsafe { libc::getuid() }
}

// ------------------------------------------------------------------------------------ requests

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum Request {
    /// The app's state in one line. Replies `Status`.
    Status,
    /// Shows the app's window (a second `kotora` sends this, then exits). Replies `Status`.
    Show,
    /// Quits the app. Replies `Status`, then the app goes away.
    Quit,
    /// The saved list: one status (`watching`, `plan`, `completed`, `on-hold`, `dropped`) or all
    /// (`None`). Replies `List`.
    List {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        status: Option<String>,
    },
    /// One more episode of the entry whose title matches; `#` and an id names it by its id on the
    /// service, here and in `Set` and `Next`. Replies `Edited`; an episode that
    /// hasn't aired yet (by the estimate) replies `Error` with `anyway` unless `anyway` is set.
    PlusOne {
        title: String,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        anyway: bool,
    },
    /// Sets the progress, status or score of the entry whose title matches. Replies `Edited`.
    Set {
        title: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        progress: Option<u32>,
        /// A status name as in `List`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        status: Option<String>,
        /// 1-10; 0 removes the score. Older `kot`s send this; a new one sends `score_text`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        score: Option<u8>,
        /// The score as the user typed it, in their own score format ("73", "7.5", "***",
        /// ":)"); `none` removes it. The app reads it (it knows the format).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        score_text: Option<String>,
        /// Mark an episode that hasn't aired yet without asking (as `PlusOne`).
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        anyway: bool,
    },
    /// The sync queue. Replies `Queue`.
    Queue,
    /// Statistics of the anime list (`manga`: the manga list) from what Kotora saved, as text.
    /// Replies `Done`.
    Stats {
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        manga: bool,
    },
    /// Sends the queue now, then reads the list again. Replies `Status`.
    Sync,
    /// What plays and what Kotora offers. Replies `Now`.
    Now,
    /// Records the offered episode (the banner's Update). Replies `Edited`.
    Confirm,
    /// Not now: hides the offer for this file. Replies `Now`.
    Dismiss,
    /// Saves the user's own Client ID for the active service (as Settings → Account's field does; optional:
    /// Kotora has its own). Replies `Done`.
    SetClientId { id: String },
    /// Starts a rewatch of a completed entry: a part of its title, or its id on the service.
    /// Replies `Edited`.
    Rewatch { title: String },
    /// Puts an anime on the list: an id on the service, or a title the service is searched for
    /// (it must find one). `status` as in `List`; Watching when `None`. Replies `Edited`.
    Add {
        query: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        status: Option<String>,
    },
    /// Episodes of the user's list that air in the next 7 days (estimated). Replies `Airing`.
    Airing,
    /// Reading manga: latest chapter, chapters to read, the next release (estimated), from
    /// MangaUpdates. Replies `Publishing`.
    Publishing,
    /// Opens the next episode's file (progress + 1) from the library folders in the player of
    /// Settings → Library. Replies `Done`, or `Error` with why not.
    Next { title: String },
    /// Writes the saved anime list as a MyAnimeList XML file at `path` (absolute; `kot` makes a
    /// relative path absolute). MyAnimeList lists only: AniList's terms don't allow exporting.
    /// Replies `Done`.
    Export { path: String },
    /// [`Request::Export`] for the manga list (its own command: an older Kotora would export the
    /// anime list instead of failing). Replies `Done`.
    ExportManga { path: String },
    /// Everything the bare `kot` dashboard shows, in one reply: what plays, the Watching list
    /// with what comes next, the queue and the last sync. Replies `Dash`.
    Dash,
    /// Takes an entry off the list (a part of its title, or its id on the service): it goes to
    /// the sync queue as a removal. Without `yes` it is held: `Error` with `anyway` and the
    /// question. Replies `Done`.
    Remove {
        title: String,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        yes: bool,
    },
    /// `kot add --manga`: a manga on the list (as `Add`). A separate command, so an older app
    /// says "bad request" instead of adding an anime. Replies `Edited` (with volumes).
    MangaAdd {
        query: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        status: Option<String>,
    },
    /// `kot fill-volumes`: volumes read from chapters read (MangaDex). Without `yes` the reply
    /// is the preview, held (`Error` with `anyway`); with it, the volumes go to the queue.
    FillVolumes {
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        yes: bool,
    },
    /// `kot set --manga`: chapters (`progress`), volumes, status or score of a manga (as `Set`,
    /// a separate command so an older app refuses instead of editing an anime). `title`: a
    /// title, or the manga's id when it is only digits. Replies `Edited`.
    MangaSet {
        title: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        progress: Option<u32>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        volumes: Option<u32>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        status: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        score_text: Option<String>,
    },
    /// `kot remove --manga`: as `Remove`, from the manga list.
    MangaRemove {
        title: String,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        yes: bool,
    },
    /// The saved manga list of the list service (Manga must be on): one status as in `List`
    /// (`watching` is Reading, `plan` Plan to read) or all (`None`). Read only. A separate command,
    /// not a field of `List`, so an older app says it doesn't know it instead of printing the
    /// anime list. Replies `List` (`progress` / `episodes`: chapters).
    MangaList {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        status: Option<String>,
    },
    /// Manga mode: `None` asks whether it is on; `Some` turns it on (the next syncs read the
    /// manga list too, one sync starts now) or off (syncs stop reading it; the saved copy stays).
    /// Replies `Done`.
    Manga {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        on: Option<bool>,
    },
}

// ------------------------------------------------------------------------------------- replies

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "reply", rename_all = "snake_case")]
pub enum Reply {
    Status(Status),
    /// `anyway`: the request was held, not refused: the same request with `anyway` set does it
    /// ("Episode 9 … hasn't aired yet").
    Error {
        message: String,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        anyway: bool,
    },
    /// `note`: a word after the list (`kot list --manga`: the last manga sync failed, the saved
    /// list shows).
    List {
        entries: Vec<Entry>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        note: Option<String>,
    },
    /// The entry after an edit; the change waits in the queue.
    Edited { entry: Entry },
    Queue { ops: Vec<QueueItem> },
    /// `None`: nothing plays.
    Now {
        now: Option<NowInfo>,
        /// What the user reads (Manga reading detection); older Kotoras send none.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reading: Option<ReadingInfo>,
    },
    /// Done, in a sentence.
    Done { message: String },
    /// The next episodes of the list, soonest first; `note` says why there are none yet.
    Airing {
        items: Vec<AiringItem>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        note: Option<String>,
    },
    Dash(Dashboard),
    /// The Publishing page's rows, in its order; `note` says why there are none (yet).
    Publishing {
        items: Vec<PublishingItem>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        note: Option<String>,
    },
}

/// What `kot` shows with no command. Every field has a default, so an older or newer app's reply
/// still reads. The app only gathers; `kot` sorts and lays it out.
#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Dashboard {
    /// The app's clock, unix seconds (`kot` counts "in 2d" and "3 min ago" from it).
    pub now_unix: i64,
    /// What plays; `None` when nothing does.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub now: Option<NowInfo>,
    /// The Watching (and rewatching) entries, in no particular order.
    pub rows: Vec<DashRow>,
    /// Changes waiting in the sync queue.
    pub queue: u32,
    /// When the list was last read or sent, unix seconds.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub synced_at: Option<i64>,
    pub offline: bool,
}

/// One Watching anime on the dashboard.
#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct DashRow {
    /// The service's id (0 from an older app); a request names the entry with `#` and this.
    #[serde(skip_serializing_if = "is_zero")]
    pub id: u32,
    pub title: String,
    /// The cover's file in Kotora's cache, once the window has shown it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cover: Option<String>,
    pub progress: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub episodes: Option<u32>,
    /// When the entry last changed, unix seconds.
    pub updated_at: i64,
    /// The next episode (progress + 1) is a file in the library folders.
    pub on_disk: bool,
    /// Unix seconds of the next episode's slot (estimated), when it hasn't aired yet.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub air_at: Option<i64>,
    /// "Wed 18:00", in the user's zone; with `air_at`.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub air_slot: String,
    /// The next episode has aired (by the estimate) but isn't on disk.
    pub aired: bool,
}

/// One Reading manga in `kot publishing`, in words as the page shows it.
#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct PublishingItem {
    pub title: String,
    /// "Ch 74", "Bone 67", "Vol 9"; empty when unknown.
    pub latest: String,
    /// "1 day ago".
    pub when: String,
    /// Chapters out but not read (`None`: unknown).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub behind: Option<u32>,
    /// "Weekly", "On hiatus".
    pub pace: String,
    /// "next ~Mon", "late".
    pub next: String,
    /// "check match", "no match", "looking": empty when matched by title or picked.
    pub flag: String,
}

/// One episode in `kot airing`. The app writes the day and time in its (the user's) zone.
#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct AiringItem {
    pub title: String,
    /// As in [`DashRow`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cover: Option<String>,
    pub episode: u32,
    /// Unix seconds (estimated).
    pub at: i64,
    /// "Today", "Tomorrow", "Saturday".
    pub day: String,
    /// "15:30".
    pub time: String,
    /// "in 1 d 6 h".
    pub countdown: String,
    /// Episodes out that the progress hasn't reached (Watching and On hold).
    #[serde(skip_serializing_if = "is_zero")]
    pub behind: u32,
    /// `behind` is Kotora's estimate (MyAnimeList's timetable), not the service's count.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub estimate: bool,
}

/// What plays, as `kot now` prints it.
#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct NowInfo {
    /// "mpv", "VLC media player", …
    pub player: String,
    /// "IPC socket", "MPRIS", "web interface".
    pub via: String,
    /// The file's name.
    pub file: String,
    pub playing: bool,
    /// The player is closed: only its question or its recorded episode is left.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub closed: bool,
    /// 0–100, by position.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub percent: Option<u8>,
    /// The anime: the list entry's title, a search hit, or the parsed title.
    pub title: String,
    /// As in [`DashRow`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cover: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub episode: Option<u32>,
    /// The file's own number when it counts across seasons and `episode` is the entry's
    /// ("Show - 22" is Part 2, episode 9).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub overall: Option<u32>,
    /// "In your list (Watching), sure: …", "Not on your list: …".
    pub matched: String,
    /// The episode Update would record.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub offer: Option<u32>,
    /// Why the offer asks even with "Update automatically" on: "Skips episode 5", "Episode 9
    /// hasn't aired yet (expected …)".
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// Not on the list and watched: what `kot confirm` does then ("Add as Completed").
    #[serde(skip_serializing_if = "Option::is_none")]
    pub add: Option<String>,
    /// The episode counts as watched (the banner shows).
    pub reached: bool,
    /// The episode recorded from here.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub recorded: Option<u32>,
    pub dismissed: bool,
    /// Seconds into the file and its length, when the player says.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub position: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub duration: Option<u32>,
}

/// The comic a reader has open (or had last), as `kot now` prints it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ReadingInfo {
    /// "YACReader".
    pub reader: String,
    pub file: String,
    /// The manga: the list entry's title, a search hit, or the series in the name.
    pub title: String,
    /// "Ch 362", "Vol 4", "Ch 362 (Vol 35)".
    pub label: String,
    /// The page and the count, when the reader says.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pages: Option<u32>,
    /// Read to the end.
    pub finished: bool,
    /// "In your list (Reading), sure: …", "Not on your list: …".
    pub matched: String,
    /// What "Mark as read" would record: "Ch 362", "Vol 4".
    #[serde(skip_serializing_if = "Option::is_none")]
    pub offer: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub recorded: Option<String>,
    pub dismissed: bool,
    /// The reader has it open now (false: closed, still asking or offering Undo). An older
    /// Kotora sends none: open.
    #[serde(default = "yes")]
    pub open: bool,
    /// `offer` is a reread of a Completed manga ("Reading it again?"), not a chapter to mark.
    pub reread: bool,
}

fn yes() -> bool {
    true
}

impl Default for ReadingInfo {
    fn default() -> Self {
        ReadingInfo {
            reader: String::new(),
            file: String::new(),
            title: String::new(),
            label: String::new(),
            page: None,
            pages: None,
            finished: false,
            matched: String::new(),
            offer: None,
            note: None,
            recorded: None,
            dismissed: false,
            open: true,
            reread: false,
        }
    }
}

/// One list entry, as `kot list` prints it.
#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Entry {
    /// The service's id (MyAnimeList or AniList, whichever is active).
    pub id: u32,
    pub title: String,
    /// "Watching", "Plan to watch", …
    pub status: String,
    pub progress: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub episodes: Option<u32>,
    /// The score rounded to 1-10 (what older `kot`s print).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub score: Option<u8>,
    /// The score in the user's own format: "73", "7.3", "★★★★☆", ":)".
    #[serde(skip_serializing_if = "Option::is_none")]
    pub score_text: Option<String>,
    /// "Waiting to sync", "Conflict in queue", "Sync failed"; `None` when synced.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub waiting: Option<String>,
    /// Watching it again (still Completed).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub rewatching: bool,
    /// Finished rewatches.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub times_rewatched: u32,
    /// Manga only: volumes read (`None` for anime).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub volumes: Option<u32>,
    /// Manga only: the volume count, when known.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub volumes_total: Option<u32>,
}

fn is_zero(n: &u32) -> bool {
    *n == 0
}

/// One change in the sync queue.
#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct QueueItem {
    pub title: String,
    /// "Progress 3 → 5", "Status → Completed, score 8".
    pub change: String,
    /// "Waiting", "Sending", "Conflict", "Failed", "Sent".
    pub state: String,
    /// The service's words for a failed change, the last error of a retried one, or what the
    /// service has in a conflict.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// What `kot status` prints. Every field has a default, so an older app's reply still reads.
#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Status {
    /// The app's [`version_line`].
    pub version: String,
    /// The signed-in account's user name; `None` when signed out.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub account: Option<String>,
    /// "MyAnimeList" (v0.1); "" when signed out.
    pub service: String,
    /// Entries on the list, all statuses.
    pub entries: u32,
    /// Changes waiting in the sync queue (waiting, failed and conflicted).
    pub queue: u32,
    /// No network: the list works from the saved copy.
    pub offline: bool,
    /// The window is open (false for a `--hidden` start).
    pub window: bool,
    /// The account mirror (0.3), when it is on for this account: absent from older apps.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mirror: Option<MirrorStatus>,
}

/// The mirror's part of `kot status`: where changes also go and what is not there yet.
#[derive(Clone, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct MirrorStatus {
    /// The mirror service ("AniList").
    pub to: String,
    /// Changes waiting or being sent, and adds still looking up their id there.
    pub waiting: u32,
    /// Changes in conflict with the mirror's website.
    pub conflicts: u32,
    /// Changes the mirror service refused.
    pub failed: u32,
    /// Entries edited on the mirror's website, waiting to be settled.
    pub web_edits: u32,
}

// ------------------------------------------------------------------------------------ transport

/// How long a client waits for one reply. This only guards against a hung app.
pub const REPLY_TIMEOUT: Duration = Duration::from_secs(30);

/// A connection to the running app.
pub struct Client {
    writer: Stream,
    /// How long `request` waits for the reply.
    #[cfg_attr(unix, allow(dead_code))]
    timeout: Duration,
    reader: BufReader<Stream>,
}

impl Client {
    /// Connects to [`socket_path`]. Fails (NotFound / ConnectionRefused) when Kotora isn't running.
    pub fn connect() -> io::Result<Self> {
        Self::connect_to(&socket_path())
    }

    pub fn connect_to(path: &Path) -> io::Result<Self> {
        #[cfg(unix)]
        let stream = {
            let stream = UnixStream::connect(path)?;
            stream.set_read_timeout(Some(REPLY_TIMEOUT))?;
            stream
        };
        // A pipe handle has no read timeout of its own: `request` puts a time limit on the wait
        // (`pipe::with_deadline`).
        #[cfg(windows)]
        let stream = pipe::connect(path)?;
        let reader = BufReader::new(stream.try_clone()?);
        Ok(Self { writer: stream, reader, timeout: REPLY_TIMEOUT })
    }

    /// Waits this long for a reply instead of [`REPLY_TIMEOUT`] (Unix: the socket's read timeout).
    pub fn set_reply_timeout(&mut self, limit: Duration) -> io::Result<()> {
        self.timeout = limit;
        #[cfg(unix)]
        self.reader.get_ref().set_read_timeout(Some(limit))?;
        Ok(())
    }

    /// Sends one request and waits for its reply. An app-side failure comes back as
    /// `Ok(Reply::Error { .. })`; `Err` means the connection itself failed.
    pub fn request(&mut self, req: &Request) -> io::Result<Reply> {
        let mut line = serde_json::to_string(req).map_err(io::Error::other)?;
        line.push('\n');
        self.writer.write_all(line.as_bytes())?;
        self.writer.flush()?;
        let mut answer = String::new();
        #[cfg(unix)]
        let read = self.reader.read_line(&mut answer)?;
        // Windows: the same wait, given up after the time limit (a hung app never holds `kot`).
        #[cfg(windows)]
        let read = {
            let (reader, timeout) = (&mut self.reader, self.timeout);
            let pipe = reader.get_ref().try_clone()?;
            pipe::with_deadline(&pipe, timeout, || reader.read_line(&mut answer))?
        };
        if read == 0 {
            return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "the app closed the connection"));
        }
        serde_json::from_str(&answer).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
    }
}

/// The listening socket. Dropping it removes the socket file (the accept thread ends with the
/// process).
pub struct Server {
    path: PathBuf,
    #[cfg(windows)]
    pipe: pipe::Listener,
}

impl Server {
    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        #[cfg(unix)]
        let _ = std::fs::remove_file(&self.path);
        #[cfg(windows)]
        self.pipe.stop();
    }
}

/// Listens on `path` and answers every request with `handler`, which runs on a per-connection
/// thread (it may block). A stale socket file from a crashed run is replaced; one that still
/// answers means another app owns it (`AddrInUse`). The accept thread sleeps in `accept`: no
/// timers, no polling.
#[cfg(unix)]
pub fn serve(path: &Path, handler: impl Fn(Request) -> Reply + Send + Sync + 'static) -> io::Result<Server> {
    if let Some(dir) = path.parent()
        && !dir.exists()
    {
        std::fs::create_dir_all(dir)?;
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))?;
    }
    if path.exists() {
        if UnixStream::connect(path).is_ok() {
            return Err(io::Error::new(io::ErrorKind::AddrInUse, format!("{} is in use", path.display())));
        }
        std::fs::remove_file(path)?;
    }
    let listener = UnixListener::bind(path)?;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))?;
    let handler = Arc::new(handler);
    std::thread::Builder::new().name("kotora-ctl".into()).spawn(move || {
        for stream in listener.incoming() {
            let Ok(stream) = stream else { continue };
            let handler = handler.clone();
            let _ = std::thread::Builder::new().name("kotora-ctl-conn".into()).spawn(move || connection(stream, &*handler));
        }
    })?;
    Ok(Server { path: path.to_path_buf() })
}

/// Windows: listens on the named pipe for `path` (see `pipe.rs`). The pipe's first instance is
/// exclusive, so a second app gets `AddrInUse`; there is no stale file to clean up.
#[cfg(windows)]
pub fn serve(path: &Path, handler: impl Fn(Request) -> Reply + Send + Sync + 'static) -> io::Result<Server> {
    let pipe = pipe::listen(path, Arc::new(handler))?;
    Ok(Server { path: path.to_path_buf(), pipe })
}

/// One request as JSON in, its reply as JSON out: what a line on the socket gets, and what the
/// app's D-Bus method takes and returns.
pub fn answer_line(line: &str, handler: &(dyn Fn(Request) -> Reply + Send + Sync)) -> String {
    let error = |message: String| Reply::Error { message, anyway: false };
    let reply = match serde_json::from_str::<Request>(line) {
        Ok(req) => handler(req),
        Err(e) => error(format!("bad request: {e}")),
    };
    // The replies are plain data: writing one can't fail.
    serde_json::to_string(&reply).unwrap_or_default()
}

fn connection(stream: Stream, handler: &(dyn Fn(Request) -> Reply + Send + Sync)) {
    let Ok(mut writer) = stream.try_clone() else { return };
    for line in BufReader::new(stream).lines() {
        let Ok(line) = line else { return };
        if line.trim().is_empty() {
            continue;
        }
        let mut out = answer_line(&line, handler);
        out.push('\n');
        if writer.write_all(out.as_bytes()).and_then(|_| writer.flush()).is_err() {
            return;
        }
    }
}

#[cfg(test)]
mod tests;
