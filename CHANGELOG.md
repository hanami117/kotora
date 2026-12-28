# Changelog

All notable changes to Kotora. Versions follow [semantic versioning](https://semver.org/).

## [Unreleased]

### Added
- **"Add it to your list?" for an anime that isn't on it.** Kotora recognised it, but had nothing to update and
  said nothing: only the Now Playing page showed a "Not on your list" card, gone once the player closed. Now the
  banner and a notification ask once it counts as watched: **Add as Completed** for a film or the last episode,
  **Add as Watching at episode 4** for any other. The question stays after the player closes, until you answer it
  or another file plays, and `kot now` and `kot confirm` know it too. It always asks, also with "Update
  automatically" on, and only for a file named after the anime: a search finds something close for any video, and
  that is still shown on the Now Playing page only. The notification is under Settings → Notifications → Update
  offered.

### Changed
- **Undo of an add takes the anime off your list again.** It stayed as Watching at episode 0.
- Statistics count a film (or a last episode) added as Completed from Now Playing as watched that day.

### Fixed
- **A season that has a name and no number was taken for another season.** A file like
  `Paper.Crane.Detective.S04E01.Noon.Bell.Road` came out as some other season: no title says "season 4", and the name
  after the episode number was ignored. Kotora now matches the series and that name together, on your list and in
  your folders, and when the anime isn't on your list a second search asks for that name. The season's other files,
  which may only have their own episode's title, are then offered as the same anime. An episode's own title changes
  nothing.
- An anime added from its details page while it played kept its "Not on your list" card, and one removed while it
  played was not looked up again.
- A notification asking about an anime goes when you pick another one in "Wrong anime…" or say "Not an anime".
- `kot now` said "Paused" for a player that was closed.
- **iOS and Android, Airing: a show that aired earlier today left Today**, as on the desktop before 0.6.0
  ([#4](https://github.com/hanami117/kotora/issues/4)). The phones' week now comes from AniList's airing schedule
  too, with the shows the season lists leave out.
- **iOS and Android, MyAnimeList lists:** Airing, Home and the New episode notifications use AniList's exact air
  times, as the desktop since 0.5.2. The note on the Airing page says which times are exact, and a notification with
  an exact time no longer says it is estimated.
- **iOS and Android, Airing:** the TV filter keeps TV specials, as on the desktop.
- **iOS and Android: a change could wait in the Sync queue forever.** When the system closed the app in the middle of
  a send, that change stayed "Sending": it never went out and couldn't be discarded. It now waits again at the next
  start and goes out, as on the desktop. Changes held by a missing sign-in were counted and not shown on the page.
- **iOS: the red number on Settings says what it wants.** It counts only what needs you: a conflict, a change that
  couldn't be sent, a sign-in. A change that goes out by itself no longer lights it. The Sync queue line in Settings
  has the same number and says what to do, and the page shows the whole error, with Try again next to Discard.
- **iOS, Settings → About:** the website and source code links are lined up under their title.

## [0.6.3] - 2026-12-21

### Fixed
- **Airing, switching between MyAnimeList and AniList while the page loads** (the rest of
  [#9](https://github.com/hanami117/kotora/issues/9)): the page now reads the service once when it starts loading
  the seasons and uses it for the list, the saved season lists and the requests. A switch meanwhile no longer shows
  or saves one service's seasons under the other's, and the answer for the service you left is dropped. The same
  for browsing other seasons.

## [0.6.2] - 2026-12-21

### Fixed
- **Airing listed some shows twice** ([#9](https://github.com/hanami117/kotora/issues/9)): with an AniList list and
  "Mirror edits to MyAnimeList" on, the page added the airing shows of the saved MyAnimeList list as well as your
  AniList ones. Each of them came twice: once as your entry, once as a show not on your list, with MyAnimeList's
  title and cover, whose AniList link opened a page that doesn't exist (a MyAnimeList id on AniList). The page
  now adds only the active list's shows.
- **A video named only by a number showed as an anime named after its folder.** A file with no title in its
  name ("123456.webm") takes the title from its folder, so one in Downloads was searched as "Downloads", and
  the closest anime the search found went to Discord. Folders that only say where files are kept now give no
  title: Downloads, Videos, Desktop, Documents and the like (also in a few other languages), Anime, Torrents,
  New Folder, a home folder and a drive's top folder. A show's own folder still names it, wherever it is.
- **Discord kept a status with nothing playing** (with GoofCord, and other clients built on Vencord's
  WebRichPresence): a short clip closed right after it started left its status up for hours. Those clients
  look up a status's cover before they show it, but apply a clear at once, so the clear landed first. Kotora
  now sends its last update once more five seconds later, which puts the right one back.
- **Discord showed a search's guess.** An anime or manga that isn't on your list, found only by a search, is no
  longer shown on Discord. One on your list is, and so is the next season of one on your list that
  anime-relations or numbering across seasons moved the episode to.

## [0.6.1] - 2026-12-08

### Fixed
- **Discord: the clock kept running while the video was paused.** The status was only updated when Kotora's window
  drew a frame, and a window that is hidden, behind the player or on another desktop gets none, so a pause, a
  resume or a seek never reached Discord (the status kept the old start and end times). It is now updated as soon
  as the player's state changes. Two smaller delays are gone too: VLC's and MPC's web interfaces were read every
  15 s while playing and every 30 s while paused (now 5 s and 3 s, on this computer only), and Kotora held a
  status back for up to 15 s after the last one (now up to three updates per 15 s go out at once, and anything
  faster is merged into the latest, under Discord's limit). Paused, the status now shows the clock stopped at
  the position ("0:19 ━━ 0:19") instead of no times, which Discord counted up from the pause. Set `KOTORA_DISCORD_DEBUG=1` to print what is sent
  to Discord and what it answers.
- **Episodes numbered across seasons** ([#7](https://github.com/hanami117/kotora/issues/7)): some releases number
  a show on from its first season, so "Show - 22" is episode 9 of "Show Part 2" when Part 1 had 13. Kotora used to
  match Part 2 and ask about "episode 22 of 11". When anime-relations has no rule for the show (a rule still
  wins), Kotora now follows the franchise's seasons on AniList (prequels and sequels, TV and ONA only: movies,
  OVAs, specials and recaps between seasons don't count), adds up their episodes and offers the right entry and
  episode: Now Playing says "Episode 9 of 11 (22 overall)" and why ("mapped from absolute numbering"), and so does
  `kot now`. It works the other way too (a file of Part 1 past its count moves on to Part 2), across three seasons
  or more, and for MyAnimeList lists (by MyAnimeList id). An airing season with no episode count yet counts up to
  its next episode; any other unknown count leaves the match unsure, as before. The library folders get the same
  mapping. The seasons are AniList's public data, asked only for a file past its entry's count and kept for a
  while (a day for an airing show, a month for a finished one), within the app's AniList budget.
- **Now Reading showed the anime playing:** in Manga mode, Now Reading added the episode's "Recognised from" card
  (file, parsed title, episode, match, your progress) below the comic or "Nothing is being read". It now shows only
  the reading; the episode is on Anime mode's Now Playing.
- **Library folders with an AniList list** used anime-relations rules with MyAnimeList ids; they now use the
  list's own ids, like the player's recognition.

## [0.6.0] - 2026-12-05

### Added
- **Update automatically, also when it skips episodes** ([#3](https://github.com/hanami117/kotora/issues/3)):
  Settings → Detection has a new switch under "Update automatically", off by default (`[updates] auto_skips`).
  With both on, a confident match that jumps past episodes (or chapters or volumes) you haven't marked, such as the
  shows you were already watching before you installed Kotora, is recorded at once instead of asked. The
  notification and the banner say what was skipped ("Updated automatically · Skipped episodes 8–10 · Waiting to
  sync"), and Undo is still there. The banner and the notification say it too when you press Update yourself on an
  episode that skips, whatever the sync state. Kotora still asks for an episode that
  hasn't aired yet, a rewatch, a player seen only by its open file, and a match it isn't sure of.
- **12-hour clock** ([#5](https://github.com/hanami117/kotora/issues/5)): Settings → Appearance → **Time format**:
  System, 24-hour or 12-hour (AM/PM) (`[display] time_format`). System follows your region settings (the locale on
  Linux, System Settings on macOS, the time format on Windows) and is 24-hour when they say nothing. Every time
  shown follows at once: the Airing page and its cards, Home, "hasn't aired yet (expected …)", "Last checked" and
  `kot airing` / `kot`.
- **Earlier and later days on Airing** ([#6](https://github.com/hanami117/kotora/issues/6)): the week view (now
  called **Week**) steps back and on: ‹ › a day, « » a week, **Today** to come back, up to four weeks back and two
  ahead. Keys: Left and Right a day, Shift with them a week, T today (`[` and `]` still change the season). A day
  gone by lists what aired, and for the shows on your list whether you watched that episode ("watched" or "not
  watched"). The days come from AniList's schedule, saved for a few weeks, so going back costs a request only the
  first time.

### Packaging
- **Linux AppImage:** `Kotora-<version>-x86_64.AppImage` (and `Kotora-x86_64.AppImage`, the same file under a
  stable name) runs on any x86_64 distribution with glibc 2.35 or later: Ubuntu 22.04+, Debian 12+, Fedora 36+.
  It is built in an Ubuntu 22.04 container by the new `appimage` workflow on every release tag, carries update
  information for AppImageUpdate (`Kotora-x86_64.AppImage.zsync`), and its update banner links to the next
  AppImage. `Kotora-x86_64.AppImage kot <command>` runs `kot`, and so does a link named `kot` to the AppImage, also
  with AppImageLauncher installed (with it, such a link used to start the app). 0.5.3 got one after its
  release.

### Fixed
- **Airing kept every show of the day** ([#4](https://github.com/hanami117/kotora/issues/4)): a show that aired
  earlier today no longer leaves Today. With exact times, Kotora placed each show by the service's "next episode",
  which moves to next week as soon as an episode airs. The days of This week now come from AniList's airing
  schedule (public data, for MyAnimeList accounts too): every episode of each day at its exact time, in your time
  zone (summer time changes included), with what aired already marked "aired". Long-running and less followed
  shows the season lists leave out are in it too. The schedule is saved by day and asked for again after a few
  hours; offline, the season's timetables fill in as before.
- **Start at login from the AppImage:** the autostart entry now runs the AppImage file, not the binary inside
  its temporary mount, which is gone after a logout. (The 0.5.3 AppImage repairs such an entry when it starts.)

## [0.5.3] - 2026-12-03

### Added
- **Episodes aired, as in Taiga** ([#1](https://github.com/hanami117/kotora/issues/1)): the progress bars of the
  list, the grids, Home and the details page show the episodes aired so far as a lighter part past what you watched,
  and an airing show says "9 of 12 aired" ("9 aired" when the total isn't known, "~9" when estimated).

### Fixed
- **Flashing posters** ([#2](https://github.com/hanami117/kotora/issues/2)): on the Airing page and in big grids on
  a Retina screen, posters no longer flash between the cover and the two-letter tile.
- **Reading detection by open files:** a torrent client seeding your comics (qBittorrent, Transmission, Deluge, …)
  is no longer taken for a reader, so it no longer shows "Reading in qbittorrent".

## [0.5.2] - 2026-11-25

### Changed
- **Exact air times on MyAnimeList:** for the airing shows you watch or plan to watch, Airing, Home, `kot airing`
  and the New episode notifications now use AniList's exact time of the next episode (usually one request after a
  sync, none while the times are fresh). When it can't be had, the time is estimated from the weekly slot as
  before. The note on the Airing page says which times are exact.

## [0.5.1] - 2026-11-24

### Fixed
- **Sign in again with another account:** the changes still waiting from your old account are no longer sent to the
  new one. While they wait, the sign-in is refused and says what to do. Desktop and Android.
- **A sync during a send:** it no longer puts the old progress back on screen (Now Playing could offer the same
  episode twice).
- **Settings:** two settings saved at the same moment no longer lose one, and a hand-edited `config.toml` (a list over
  several lines, a comment after a `[section]`) no longer stops Kotora saving. Your comments and layout stay.
- **MyAnimeList sign-in:** after a month away, Kotora no longer ends in "sign in again".
- **Statistics:** undoing a rewatch you just started no longer counts the whole show as watched.
- **Recognition:** a recap numbered "12.5" is read as episode 12, not episode 5.

## [0.5.0] - 2026-11-19

### Added
- **Statistics** (sidebar, Kotora, Statistics; follows the Anime | Manga switch): episodes watched and time
  watched (chapters and volumes read), this week, month and year, a calendar of the last year, your streak, when
  you watch, what you watched most lately, your statuses and scores, top genres and studios (authors for manga),
  and the airing shows you watch. It is built from Kotora's own activity log, so it counts "since you started
  counting" (Kotora says from when), works offline and the same on MyAnimeList and AniList. Also in the Go menu
  (macOS) and as `kot stats [--manga]`.
- **Activity log:** Kotora now notes when you record an episode, a chapter or a volume, for the Statistics page.
  It stays on your computer, also after you sign out. Undo takes an entry back; imports and website edits are not
  activity.
- **Manga rereads:** when you read a Completed manga to the end again, Kotora asks "Reading it again?" (banner,
  Now Reading, notification, `kot confirm`). It never starts a reread by itself. Yes starts the reread; the last
  chapter ends it and adds one to the reread count. Undo puts the entry back.

### Changed
- The database gets a new `activity` table without a schema change (still schema 12), so 0.4.4 can still open it.

## [0.4.4] - 2026-11-18

Small release: you choose what Discord shows in the compact status line. No database change.

### Added
- **Discord:** a "Show in status" choice (Settings → General → Discord): what Discord shows after the activity icon in
  the member list and the mini profile. **Anime title** (the default, as before), **App name** (Kotora) or
  **Episode** ("Episode 7 of 24", "Chapter 362"). It applies at once, and is saved as `status` in the `[discord]`
  section of `config.toml` (`app`, `title` or `episode`).

## [0.4.3] - 2026-11-18

Small fix release for narrow windows. No database change.

### Fixed
- **Details page:** below 780 pt wide the entry panel now stacks under the hero, so the title wraps instead of
  being cut off.
- **Publishing card (manga):** the "Wrong or missing series?" label wraps, the link field has a shorter
  placeholder, the Source chips are tidier and the footnote has more room.

## [0.4.2] - 2026-11-18

Small fix release for Windows. No database change.

### Fixed
- **Windows:** reading detection no longer puts the folders in the series title. Comic file paths were split at `/`
  only, so a path like `C:\Users\…\Title v11.cbz` became one long name. They are now split at `/` and `\`.

## [0.4.1] - 2026-11-18

Small release: Quit with Ctrl+Q on Linux and Windows, a Support Kotora card in About, and Windows is no longer
called a preview. No database change.

### Added
- **Linux and Windows:** Ctrl Q quits Kotora, even from the tray, also while you type in a search box. (macOS has ⌘Q.)
- **Support Kotora** (Settings → About): a heart, one line and a button that opens Kotora's Ko-fi page. Kotora stays free, and nothing else asks.

### Changed
- **Windows is no longer called a preview:** About says "Version 0.4.1", and the installer, its entry in Installed apps,
  the README and the release notes drop the word. Kotora is still not signed, so SmartScreen still asks once.

## [0.4.0] - 2026-11-17

Kotora now notices the manga you read in your own comic files and asks to mark the chapter, as it does for an
episode (with Manga on: YACReader is watched by default, other readers when you turn them on). It can also show
what you watch or read as your Discord status, off until you turn it on. No database change.

### Added
- **Reading detection (Manga).** Read a chapter to the end and Kotora asks "Mark Ch 120 of *Title* as read?"
  (banner, notification, `kot confirm`), with **Mark read**, **Not now** and **Wrong manga…**. It only counts
  forward, and the edit goes through the sync queue with Undo, like an episode. Settings → Manga → Reading
  detection.
  - **YACReader** (macOS, Linux, Windows; on by default): Kotora reads YACReader's own library, read only, so it
    knows the exact page. YACReader's libraries are found by themselves; you can add others.
  - **Any other reader** (macOS, Linux; off by default): Kotora sees which comic file a reader has open (Simple
    Comic, MComix, Okular, Preview, …), not the page. A chapter counts when the next one opens, or after it has
    been open for 10 minutes; Kotora always asks for these.
  - File names: `Title v04.cbz` is volume 4, `Title c120.cbz` is chapter 120, `Title v35 c362.cbz` is chapter 362
    (and volume 34 done). Files: `.cbz .cbr .cb7 .zip .pdf`, or a folder of images.
  - Matching uses your manga list and remembers your pick; a series not on your list offers "Add as Reading".
    VIZ's Dragon Ball Z volumes ask about Dragon Ball, renumbered (Z vol 11 = Dragon Ball vol 27).
- **Now Reading:** in Manga mode, the sidebar's Now Playing shows the comic that is open, its cover and its match.
- **Continue reading** (YACReader): a manga's page, its right-click menu and Now Reading say where you stopped
  ("Stopped at Vol 11 · p. 87/190") and open it in YACReader at that page, or the next volume after a finished
  one.
- **Discord Rich Presence** (off by default; Settings → General → Show on Discord): the anime you watch ("Episode
  7 of 24", with the player's times) or the manga you read, with the cover and a button to the entry. You can
  hide the title, or the status while paused. Works with the Discord app (on Linux also the Flatpak and Snap
  ones) and with Vesktop or arRPC. Kotora only talks to Discord on your own computer. See
  [docs/DISCORD.md](docs/DISCORD.md).
- Settings → Notifications → Manga: **Chapter read offered** and **Chapter recorded**.
- `kot now` also says what you read last; `kot confirm` and `kot dismiss` answer a reading question.
- Logs: reading detection says what it sees on stderr (`kotora: reading: …`, file names only);
  `KOTORA_DEBUG_READING=1` adds more.
- Settings → About shows the copyright, © 2026 Thomas Lonigro.

## [0.3.2] - 2026-11-17

Kotora now opens on Home, and Settings lets you choose what it opens on. Home's Airing this week says the day
each episode airs, not just the time. No database change.

### Changed
- Kotora opens on Home.
- Home → Airing this week: each card says when, in your time zone, as the Airing page does ("Today 18:30",
  "Tomorrow 01:00", "Thu 23:00"); the episode moves to the chip on the poster.

### Added
- Settings → General → On startup: **Open on** (Home, or the last page: the one shown when Kotora was last
  closed or hidden) and **Mode** (Last used, Anime or Manga). A page that no longer makes sense (a removed
  entry's details, a Manga page with Manga off) opens Home. In `config.toml`: `[startup] open_on`, `mode`
  (and `last_page`, kept by Kotora); a value that isn't a choice is a warning on stderr, never an error.

### Fixed
- Home: the last line under the posters (Airing this week, Plan to watch) was cut at the bottom (the "p" of
  "Ep").

## [0.3.1] - 2026-11-17

Release data for manga, and episodes to watch. In Manga mode, Publishing (in Airing's place) shows each Reading
manga's latest chapter, how many you have left to read and an estimate of the next one, with release data from
MangaUpdates and MangaDex; New chapter notifications are there too, off until you turn them on. Airing now says
how many episodes are out that you haven't watched. No database change.

### Added
- **Publishing (Manga mode):** the sidebar's Airing becomes Publishing when the switch is on Manga. For each
  manga on Reading it shows the latest chapter out and when ("Ch 74 · 1 day ago"), the chapters you haven't read
  yet ("10 to read", or Caught up), and an estimate of the next one from the gaps between past releases
  ("Weekly, next ~Thu", "Every 2 weeks", "Monthly", "Irregular", "On hiatus" after a long quiet spell, "late"
  when one is overdue). Sort by next release, most to read or latest release; `+1` on each row; the title opens
  the manga's page. Release data comes from MangaUpdates' public API (no account): Kotora finds each series by
  title (MangaUpdates has no MyAnimeList or AniList ids), and marks a doubtful match "Check match". A row's
  panel shows the match, the recent releases and a field for the right mangaupdates.com/series/… link, which
  Kotora remembers (Reset goes back to the search). Odd chapter names ("Bone 67", "Night 259", "79.1") and
  volume-only series work. MangaUpdates is asked only with Manga on, only for Reading manga, at most every 4
  hours per series (Refresh asks now), 20 requests a minute at most; answers are saved, so the page works
  offline. Dates are estimates: MangaUpdates lists scanlation and official English releases as groups report
  them. Offline (forced, or no network) the page shows the saved releases at once with their age ("Offline:
  MangaUpdates data from 3 hours ago; can't refresh now."), asks nothing and announces nothing; a refresh that
  fails says why and keeps the saved releases. The details card and `kot publishing` say the same.
  Kotora also reads each series' MangaUpdates record: the latest chapter is the higher of the record and the
  releases (scanlation release lists stop when an official simulpub starts, so the record is often ahead; its
  chapter shows "date not tracked" and no estimate: "Ongoing, release dates not tracked"). Finished and On hiatus
  come from your list's status (MyAnimeList or AniList) first, then MangaUpdates' status, never from a gap in
  releases alone.
  MangaDex is a second source (Settings → Manga → Release data, both on by default; one always stays on):
  its chapter feed includes official chapters it links to (MANGA Plus and others), and a series is used only
  when it links to the manga's MyAnimeList or AniList id, never by title alone. Each manga uses the source with
  the higher latest chapter, or the one picked in its panel (Auto / MangaUpdates / MangaDex); the panel says
  which, and takes a MangaUpdates or MangaDex link. When you've read past every source's latest chapter, the
  row says "Read 362 · ahead of release data" instead of an old chapter and "Caught up".
- **Publishing card** on a Reading manga's details page: latest chapter, to read, next release (estimate), the
  MangaUpdates match with its link and the same fix.
- **New chapter notifications** (Settings → Notifications → Manga, off by default): "New chapter of Title: Ch 75"
  for a Reading manga, once per chapter, only when it is new (the last two days) and past what you've read. With
  it on, Kotora checks MangaUpdates every 30 minutes for series older than 4 hours. Linux, macOS and Windows,
  like the airing notifications; a click opens the manga's page.
- **`kot publishing`** (also `kot chapters`): the Publishing page in the terminal.
- **Episodes to watch on Airing:** for the shows you're watching (or have on hold), the week rows and the season
  cards say how many episodes are out that you haven't watched ("3 to watch", "Caught up", "Not aired yet").
  On AniList it is exact (the episode before the next airing; a finished show's count); on MyAnimeList it is
  Kotora's estimate from the start date and weekly slot, marked "~3 to watch", and exact when the mirror's
  saved AniList list knows the next airing. The season grid has a "Most to watch" order; Continue watching on
  Home and `kot airing` say the same.

## [0.3.0] - 2026-11-17

Manga. Your MyAnimeList or AniList manga list now lives in Kotora next to your anime: list pages, posters,
details, an editor, search, add and remove, Continue reading on Home, export and import, the account mirror and
`kot`, and volumes read filled from chapters read with MangaDex. Manga is off until you turn it on (the Anime |
Manga switch), so nothing changes for a list without it.

### Added
- **Manga (MyAnimeList and AniList):** an Anime | Manga switch under the account in the sidebar. Its first press
  turns Manga on (off by default, so nobody pays extra requests): syncs then read your manga list too. Manga mode
  has its own Reading, Plan to read, Completed, On hold and Dropped pages (filter box, sort, chips for
  Publishing, Finished and On hiatus), a details page (authors, serialization on MyAnimeList, published dates,
  chapters and volumes) and an editor for status, chapters, volumes, score and rereads (AniList's Rereading).
  Edits go through the same sync queue as anime. Progress shows chapters, volumes or both, whichever you have
  read; `+1` steps chapters (volumes for a list read by volume). The switch is remembered (`[display]
  list_kind`). On AniList, scores are in your AniList score format everywhere, authors come from AniList's
  staff, and manga, manhwa, manhua, light novels and one-shots get MyAnimeList's labels; the rate budget is the
  one anime uses (25 requests a minute), and AniList data is still never exported. Now Playing and Airing stay
  anime only.
- **Manga posters, search, add and remove.** The manga pages have the List / Grid / Large views, kept apart from
  the anime pages' (`[manga_views]`); posters show what you read (Ch and/or Vol) with `+1` on hover (always on
  Reading). The Grid and Large views take the arrow keys, Enter, and + / − like the anime ones (which gain + / −
  too). Search (Ctrl/⌘ K) has an Anime | Manga toggle (Tab in the box switches; it opens on the sidebar's kind)
  and finds your manga and your service's (a MyAnimeList or AniList manga link opens its page); results add as
  Reading or another status, as does a manga's details page. Remove from list on a manga's right-click menu and
  its details page works like the anime one: it asks first, leaves at once, waits in the sync queue with Undo,
  and a manga changed on the website meanwhile becomes a conflict instead of being deleted. The right-click menu
  also has Move to, Score, +1 chapter, Edit and Open on MyAnimeList (or AniList).
- **Continue reading on Home:** with Manga on, under Continue watching: Reading and rereads with a next chapter
  (or volume), with +1, details on a press and the manga menu on a right-click.
- **Export and import your manga list:** with Manga on, Settings → Account has Export manga list… and Import
  manga list… beside Export anime list… and Import anime list…, and `kot export --manga FILE` writes the file.
  It is MyAnimeList's own manga export format (status, chapters and volumes read, score, times read, rereading,
  start and finish dates where Kotora has them). The import reads `.xml` or `.xml.gz`, compares first (new,
  different, same, entries it can't use) and works as the anime one: "Add new only" or "Add new and update", a
  higher chapter or volume count wins, a score fills an empty one, you choose when the statuses disagree,
  everything goes through the sync queue, and "Undo import" takes back what hasn't been sent. An anime file given
  to the manga import (or the other way round) is refused with a message saying which list it is. Export is
  MyAnimeList only (AniList's API terms don't allow exporting from AniList); importing a manga file into AniList
  works, its MyAnimeList ids looked up on AniList.
- **The account mirror covers manga:** with Manga on, every manga change you make (chapters, volumes, status,
  score, rereads, adds and Remove from list) also goes to the other service, through its own queue, with the
  same rules as anime: matched by MyAnimeList id (manga not yet on AniList are looked up there), scores compared
  on the 1-10 scale, edits made on the other service's website never overwritten (they show in the Queue to
  settle), and a removal stops as a conflict if the manga changed there. Turning the mirror on compares the
  manga lists too, in the same preview; with the mirror already on, Settings → Account offers "Align manga
  lists" once.
- **With the mirror on, both "Open on" links:** details pages (anime and manga) and the right-click menus link
  to MyAnimeList and to AniList, whenever the other service's id is known (MyAnimeList's from the MyAnimeList
  id; AniList's from its saved list). Without the mirror, the one link of your service, as before.
- **Volumes from chapters (MangaDex):** with Manga on, Settings → Account → Fill volumes from chapters… looks up
  your manga on MangaDex (matched by MyAnimeList id, or AniList id) and sets volumes read from chapters read, by
  MangaDex's volume tables. A preview first ("Ch 171 → Vol 0 → 19", plus what MangaDex doesn't have and what is
  already right or higher), with "Look up again" to ask MangaDex anew instead of using its saved answers;
  volumes are never lowered; changes go through the sync queue with Undo, and to the mirror too when it is on.
  The manga editor has a "Vol from chapters" button that fills its Volumes field (you still save). Only when you
  ask: no background requests, under 3 a second, each series saved for 30 days. Volume data: MangaDex.
- **Manga in `kot`:** `kot manga on|off` (the same switch); `kot list --manga [STATUS|all]` (the saved manga
  list in aligned columns, by the same chapters / volumes rule); `kot set --manga TITLE|ID [CH] [--volumes N]
  [--status S] [--score SCORE|none]` (as the manga editor does; a TITLE made only of digits is the manga's id:
  `kot set --manga 24 258` is manga 24, chapter 258); `kot add --manga QUERY|ID` and `kot remove --manga
  TITLE|ID`; `kot fill-volumes [--yes]` (prints the volume preview and fills only after a yes). Manga must be on.
- **`kot status` shows the mirror** when it is on, like the sidebar's account chip: `demo_user on MyAnimeList ⇄
  AniList · 329 entries · synced · mirror: 2 waiting` (and conflicts, failed changes and website edits to settle,
  if any).

### Changed
- Settings → Account names the kind: Export list… and Import list… are now **Export anime list…** and **Import
  anime list…**, beside Export manga list… and Import manga list…; the messages, file dialogs and `kot help` say
  so too (`kot export FILE` still writes the anime list; `--manga` the manga list).

### Fixed
- If Kotora stops by itself, the reason is now kept in `~/.local/state/kotora/crash.log` (Linux and macOS):
  started hidden or at login, with no terminal, the message was lost.
- Settings in a wide window scrolls again when a section is taller than the window: the import, mirror and
  volume previews that open under their rows were cut at the window's bottom with no way to reach them. A
  preview now scrolls into view when it opens, and a button that is off still looks like a button.
- With the mirror on, "Queued N changes" after a fill or an import says they are mirrored to the other service
  too (they always were), and the import preview says where changes go.
- A failed manga sync is no longer silent: the manga pages and the sidebar say so (with Retry), and `kot list
  --manga` says why instead of "wasn't read yet".

## [0.2.1] - 2026-11-17

### Added
- **Windows (preview):** Kotora now runs on Windows 10 and 11 (x64). An installer for your account only (no
  admin rights, Start menu entry, `kot` on your PATH) and a zip. Players are found with no setup (mpv, mpv.net,
  MPC-HC, MPC-BE, VLC, PotPlayer), with one-click precise detection for mpv and MPC; notifications with Yes /
  Not now, start at login, the tray icon and the daily update check work as on Linux and macOS. Not signed yet:
  Windows SmartScreen asks once ("More info", "Run anyway").
- **Export your list:** Settings → Account → Export list… writes your anime list as a MyAnimeList XML file (the
  format MyAnimeList's own export uses, which MyAnimeList, AniList, Kitsu and Taiga import): status, episodes,
  score, rewatches, and start and finish dates where Kotora has them. Also `kot export FILE`. MyAnimeList lists
  only: AniList's API terms don't allow exporting list data from AniList, and Kotora says so instead.
- **Import a list:** Settings → Account → Import list… reads a MyAnimeList XML export (`.xml`, or `.xml.gz` as
  MyAnimeList ships it) and compares it with your list first: new, different, same, and entries it can't use.
  Pick "Add new only" or "Add new and update": a higher episode count wins, a score fills an empty one, and you
  choose when the statuses disagree (say Dropped against Completed). Everything goes through the sync queue at
  the service's pace, works offline, and "Undo import" takes back what hasn't been sent. Into AniList, the file's
  MyAnimeList ids are matched to AniList's anime first. Anime only for now; dates and notes are not imported.
- **Mirror your list to the other service:** signed in to both MyAnimeList and AniList, turn on Settings → Account
  → "Mirror edits to AniList" (or MyAnimeList). Kotora first compares the two lists by MyAnimeList id and shows
  what differs: only on one side, different values, the same, and anime it can't match. Then pick once: your main
  list wins (the other becomes a copy), merge (what is missing is added on each side, the one further along wins,
  and you choose when statuses disagree), or don't align (only new edits). From then on every change you make in
  Kotora, and every edit made on the main service's website, also goes to the other list through its own queue at
  its own pace; a failure on one side never holds up the other. Edits made on the mirror's website are never
  overwritten: they show in the Sync queue with "Use …'s" and "Leave both as they are". Scores are compared on
  MyAnimeList's 1 to 10 scale, so a MyAnimeList 7 and an AniList 73 count as the same and neither is rounded.
  Turning the mirror on never removes anything. Anime only; AniList entries without a MyAnimeList id are listed
  as not mirrored. The mirror is marked Beta in Settings for now.
- **Remove from list:** in an entry's right-click menu, on its details page and as `kot remove TITLE` (or its
  id). Kotora asks first, then the anime leaves your list at once and the removal waits in the sync queue like
  any change, so it works offline. Undo on the note that shows, or on the Sync queue page, puts it back until
  it is sent. If the entry changed on MyAnimeList or AniList after you removed it, the queue shows a conflict
  instead of deleting it: Remove anyway, or Keep it. With the mirror on, the anime is removed from the other
  service too (the confirm says so), through the mirror's queue with the same conflict check. An anime removed
  on the service's website is not removed from the mirror: only removals made in Kotora are mirrored, so a
  list that loads short can never delete anything on the other service.
- **The list filter searches online when nothing matches:** type a title that isn't on your list in the list's
  filter box (Ctrl F) and, after a short pause, MyAnimeList's or AniList's results show right under "No match in
  your list". Open one for its details, or add it with + Watching. It searches like the Search page does
  (3 letters or more, the same pause and rate limit, answers kept for a while), and not at all while something on
  your list matches.

### Changed
- **Scores in your AniList score format:** the list, the posters, the editor, the details page, the Score menu
  and `kot` show and set scores the way you score on AniList: 100 points (73), 10 points with a decimal (7.3),
  10 points, 5 stars or 3 smileys. Kotora reads the format from your AniList settings with each sync.
  `kot set TITLE --score 7.3` (or `73`, `***`, `:)`) takes it the same way. MyAnimeList stays 1 to 10.
- **The account chip shows the mirror:** with the mirror on, the sidebar's account chip reads "MyAnimeList ⇄
  AniList" (main ⇄ mirror), says where changes also go when you rest the pointer on it, and shows a dot while the
  mirror has changes waiting, in conflict or failed, or website edits to settle. The Sync queue badge counts the
  mirror's waiting changes the same way as the main list's.
- **kotora-bin is built by the release workflow:** a tag push builds the Linux tarball in an Arch container,
  adds it and its checksum to the release, and (after approval) updates kotora-bin on the AUR.

### Fixed
- **AniList scores keep their precision.** A 73 was saved as 7 and could go back to AniList as 70. Kotora now
  keeps every score on AniList's 100-point scale, and picking the score that already shows (4 stars for a 73)
  changes nothing. The saved list is upgraded on first start (a copy, `kotora.db.schema-11.bak`, is kept beside it).
- **A file's season beats an old pick.** A file naming season 3 no longer matches the season 1 you once picked for
  the same title: the list's season 3 wins, else a search hit for that season ("not on your list: add?"). Files
  without a season keep their picks.
- **The Linux tray's Play next works on KDE Plasma.** Episodes showed as bold section headers or greyed out, the
  long ones lost their episode number, and picking one didn't play it. Every episode is now a plain item that
  plays like the Up next button, long titles are shortened with "…" and keep " · Ep N", and Show and Quit sit
  above the Play next list.
- **Now Playing follows list changes.** When an entry is added or removed (a sync, the queue) while a file plays,
  Kotora recognises the file again instead of showing "In your list ()" with no status or cover.

## [0.2.0] - 2026-11-16

### Added
- **AniList:** sign in with AniList instead of MyAnimeList (anime lists). Pick it on the first screen or in
  Settings → Account ("Use AniList"); Kotora keeps one service at a time, and each keeps its own saved list,
  sign-in and waiting changes, so switching back loses nothing. Sign-in is one click: Kotora has its own
  AniList API client built in, so it opens AniList's page in your browser, you press Approve, and you are back
  in Kotora (no client secret, nothing to register). "Use my own client ID…" in Settings → Account is there
  for the advanced case, and a token pasted from AniList's page works when the browser can't reach Kotora. Rewatches
  are AniList's "Repeating"; scores go to AniList in your own score format. Detection, the sync queue, search,
  details, Airing and `kot` work the same with either service.
- **Exact airing times on AniList:** the next episode's time comes from AniList's schedule, so breaks and delays
  no longer throw off "not aired yet" and the Airing timetable.
- **Alt 1 to 5 for the list pages:** Settings → General → Keyboard → List page shortcuts picks Ctrl (⌘ on macOS)
  or Alt (Option) for the keys that open Watching, Plan to watch, Completed, On hold and Dropped (`[keys] pages`
  in config.toml). They work while you type in a search box too. Ctrl , Ctrl K and Ctrl F stay as they are.

### Changed
- **`kot config client-id ID`** saves your own client ID for the service in use (MyAnimeList or AniList), and
  **Use Kotora's built-in ID** in Settings → Account works for both.
- A saved list from a newer Kotora is refused with "Update Kotora to open it", and left as it is.

### Fixed
- **An anime added from Now Playing** ("Add as Watching") gets its episode count, type and cover right away.
  Before, it kept only its title ("3 / ?", a lettered tile, no type) until a later sync, or for good on AniList
  while the add waited to be sent. Anime already saved that way are filled in at the next sync.
- **Linux shortcuts:** Ctrl , opens Settings and Ctrl 1 to 5 open Watching, Plan to Watch, Completed, On Hold
  and Dropped. They only worked from the macOS menu bar before.
- **`kot --version`** shows branch and commit only for builds made in Kotora's own git repository. A build
  from a source tarball that sits inside another git checkout (an AUR helper's clone, say) no longer picks
  up that checkout's facts.

### Upgrading from 0.1
- Kotora 0.2 upgrades the saved list's database (`~/.local/share/kotora/kotora.db`) when it first starts, and
  keeps the 0.1 file beside it as `kotora.db.schema-9.bak`. Your list, sign-in, waiting changes and settings
  carry over; MyAnimeList stays your service until you choose AniList.
- Kotora 0.1 can't open the upgraded database: it says the saved list is from a newer Kotora, and changes
  nothing. To go back to 0.1, quit Kotora, put `kotora.db.schema-9.bak` back as `kotora.db` and delete
  `kotora.db-wal` and `kotora.db-shm` if they are there. Changes made in 0.2 are lost; the next 0.2 start
  upgrades the file again. Kotora 0.1 doesn't know the AniList sign-in and may drop it: sign in to AniList
  again after coming back to 0.2.

## [0.1.3] - 2026-11-16

### Changed
- **Signing in to MyAnimeList is one click.** Kotora now has its own MyAnimeList client ID built in (a client ID is
  public by design, as in Taiga), so there is nothing to register or paste. The setup wizard is three steps:
  Welcome, Sign in, Done. A client ID you saved earlier keeps being used.
- **Your own client ID is an advanced option:** Settings → Account → **Use my own client ID…**, and **Use Kotora's
  built-in ID** to go back. `kot config client-id ID` still works, and so does `KOTORA_MAL_CLIENT_ID` (it wins).

### Packaging
- `kotora-bin` is on the AUR (prebuilt x86_64 binary). AUR `kotora` 0.1.2-2 fixes `kot --version`.

## [0.1.2] - 2026-11-16

### Added
- **`kot` with no command is a dashboard:** a now-playing line (player, title, episode, time, and whether an
  update is offered), then your Watching list sorted by what you can watch next: a progress bar with
  watched/total, and NEXT ("▶ Ep 6 on disk", else the next air time like "Wed 18:00 (in 2d)", else
  "aired · not on disk"), then the sync queue and the last sync. It fits the terminal width, uses colour only
  on a terminal with `NO_COLOR` unset, and is plain text when piped. The data comes in one request, and an
  older Kotora that doesn't know it makes `kot` print the status lines instead.
- **`kot status --short`** prints the status as one line.
- **`kot schedule`** is another name for `kot airing`.

### Fixed
- **`kot` picks the right anime when a title matches several:** a title that is exactly what you typed (any
  title, any case) wins over titles that only contain it. `kot next`, `kot +1` and `kot set` prefer the anime you
  are watching or rewatching, and `kot next` then the ones whose next episode is in your library. If more than
  one is left, the "N anime match" error lists those first.

## [0.1.1] - 2026-11-16

### Added
- **Play next in the tray:** the menu bar (macOS) or tray (Linux) menu lists up to 8 Watching anime whose next
  episode is a file in your library folders ("Title · Ep N", most recently updated first); picking one opens it
  as ▶ Play does. Opening the menu (macOS) or the window looks for new files.

### Changed
- Library folders are no longer walked every 5 minutes: Kotora looks again when the window is shown or the tray
  menu opens (at most once a minute), on Rescan, and when the folders change. At rest nothing runs.

### Fixed
- Now Playing: when the playing file matches no anime, the "Offer at N%" label and the threshold tick are
  hidden (no update is ever offered), and the button says "Pick anime…" instead of "Wrong anime…".

## [0.1.0] - 2026-11-16

First release. MyAnimeList only. Linux (built from source or the AUR) and macOS (Apple silicon, a DMG).

### Added
- **Your list:** Watching, Plan to watch, Completed, On hold and Dropped, as rows, a grid or large cards, with
  covers, progress, score, airing information, status chips, a Sort menu and search. A right-click menu on rows,
  posters and Home cards. The list is kept in a local SQLite database and works offline.
- **Home:** shelves for what you're watching, what's next and what's airing.
- **MyAnimeList sign-in** with PKCE (no client secret). A setup wizard asks which service you use and walks you
  through getting a Client ID; `kot config client-id ID` does the same. Tokens are stored in a private file. The
  account card opens a Profile page; the sidebar shows your MyAnimeList picture.
- **Edits and the sync queue:** change progress (`+1`), score and status, and rewatch a completed anime. Changes
  wait in a visible queue, are sent in order, retried with backoff, and conflicts with changes made elsewhere are
  shown.
- **Detection:** mpv (IPC socket), MPRIS players on Linux (VLC, mpc-qt, Celluloid, Haruna, SMPlayer, …), IINA and
  VLC's web interface on macOS, and a zero-setup process source that finds a player by its open video file. A
  watched-time rule decides when an episode counts. Now Playing shows the live position. When mpv or IINA is seen
  by its open file only, Kotora offers once to turn on precise detection (one line in `mpv.conf`, only when you
  click).
- **Recognition:** file names are parsed with anitomy-ng and matched to your list, with season handling and
  anime-relations (a "Season 2 - 15" release goes to the right MyAnimeList entry).
- **Updates ask first:** an offer to record the episode (Update, Not now, Wrong anime…). Updating automatically is
  a switch, off by default, with Undo. It still asks when the episode would skip one or hasn't aired yet.
- **Not aired yet:** `+1`, the editor and `kot +1` / `kot set` ask "Mark anyway?" for an episode past the airing
  estimate (`kot`: `--anyway`). Only the total episode count is a hard limit.
- **Add as Watching at episode N:** one button on Now Playing's "Not on your list" card adds the anime and records
  the playing episode in one change.
- **Search and add:** search your list and MyAnimeList together (Ctrl K), open a MyAnimeList id or link, add with
  one click, and a details page with synopsis, score, studios and your own entry.
- **Airing:** this week and this season from MyAnimeList, and a season picker for the seasons before and after.
- **Library folders and Play next episode:** Settings → Library takes the folders where your anime are. Kotora
  finds the episodes and links them to your list. ▶ on Watching rows, Play on the details page, "Up next" on Now
  Playing, a middle-click or P, and `kot next TITLE` open the next episode in the player you choose.
- **Notifications** with a switch for each: Episode detected (off by default), Update offered (Update, Not now),
  Episode recorded (Undo), Started airing and New episode. A new notification about an episode replaces the last.
- **Tray and start at login:** closing the window keeps Kotora running in the tray (Linux) or the menu bar (macOS),
  so detection keeps working. Settings can start Kotora at login and in the background.
- **macOS:** a menu bar (About, Settings… ⌘,, a Go menu), and the system's parts follow Kotora's theme.
- **Themes:** dark, light, or follow the system. A title language setting (romaji, English or Japanese).
- **Settings** in sections (General, Appearance, Account, Detection, Library, Notifications, About) with a search
  field.
- **Update check:** once a day Kotora asks kotora.moe whether there is a newer version and shows a banner. It never
  downloads anything by itself, and Settings → About Kotora → Check for updates turns it off. See Privacy in the
  README for what it sends.
- **小虎** beside the logo and in the window title, and a short claw-mark startup animation (Settings → Appearance →
  Startup animation; a fade with Reduce Motion).
- **`kot`:** `status`, `list`, `+1`, `set`, `add`, `next`, `queue`, `sync`, `now`, `confirm`, `dismiss`,
  `config`, `show`, `quit`.
- A single instance per user; `kot` and the app share one socket.
- `install.sh` for Linux, a desktop entry and icons, an AUR package, and a macOS DMG (ad-hoc signed, not
  notarized).

### Not in this release
- AniList, several accounts, a corrections UI, manga, and an AppImage (planned for later versions).
