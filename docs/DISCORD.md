# Discord Rich Presence

Settings → General → **Show on Discord** shows what you watch as your Discord status. It is off by default;
when it is off, Kotora starts nothing for it.

## What it does

- Kotora talks to the **Discord app on the same computer** over its local socket (a Unix socket
  `discord-ipc-0` to `9` in `$XDG_RUNTIME_DIR` or `$TMPDIR`, including the Flatpak and Snap folders; on Windows
  the named pipe `\\.\pipe\discord-ipc-N`). Kotora makes no connection of its own, and Discord's servers fetch
  the cover image themselves.
- One worker thread, started only while the switch is on. Discord not running: it looks again every 30 seconds,
  quietly. Updates go out at most three per 15 seconds (Discord's limit is five per 20), so a pause or a seek right after another update shows at once; faster changes are merged into the latest. VLC's and MPC's web interfaces are read every 5 seconds while playing and every 3 while paused, so a pause shows within a few seconds with them (mpv, IINA and MPRIS players tell Kotora at once).
- Watching an episode: "Watching Kotora", the title, "Episode 7 of 24", and the player's start and end times
  while it plays ("Paused" and a clock stopped at the position while it is paused: with no times at all Discord counts up from the pause). Reading a chapter (reading detection in YACReader
  or an open comic file, Manga mode on): the title and "Chapter 362" or "Volume 35", with the cover and a
  "View on ..." button to the manga (Discord has no reading type, so it shows as "Playing Kotora"; "Reading
  manga" when the title is hidden). It ends when the comic closes (the reader's process or file is gone), or when
  reading detection stops. An episode that plays wins over a comic.
- Show in status (Settings → General → Discord) picks what Discord prints after the activity icon in the
  member list and the mini profile, instead of the app name: **App name** ("Kotora"), **Anime title** (the
  default; your title language) or **Episode** ("Episode 7 of 24", "Chapter 362"). It is Discord's
  `status_display_type`, and applies at once. With no second line (a chapter without a number) it shows the title.
- Only an anime or manga on your list is shown, or the next season of one on your list that anime-relations
  or numbering across seasons moved the episode to. A match that only a search found (Now Playing says "Not on
  your list") is not shown: it can be a guess. Add it to your list and it shows.
- The status is cleared when nothing plays or is read, when you turn the switch off and when Kotora quits.
- Five seconds after the last update, Kotora sends it once more. Clients built on Vencord's WebRichPresence
  (arRPC: GoofCord, Vesktop with it on) handle each update on its own, and a clear sent right after a status
  with a new cover could land before it: the status then stayed with nothing playing. The repeat fixes the
  order. Discord's own app shows no difference.
- For the same reason Kotora keeps the connection when it quits or crashes within those five seconds: it clears
  the status, waits for the rest of them and clears it again. Its window is closed by then. Only a process killed
  from outside can still leave such a status up; reload the client (Ctrl+R) to remove it.
- Options: show the cover; show a button ("View on AniList" or "View on MyAnimeList"; you don't see your own
  buttons, others do); hide while paused or idle; hide the title (shows "Watching anime", no cover, no button).
- `config.toml`:

  ```toml
  [discord]
  enabled = false
  client_id = ""        # your own Discord Application ID; empty: the one built into Kotora
  cover = true
  buttons = true
  hide_paused = false
  hide_title = false
  status = "title"      # Show in status: "app", "title" or "episode"
  ```

## Creating the Discord Application (once, by whoever builds Kotora, or by you for your own copy)

1. Open <https://discord.com/developers/applications> and sign in. **New Application**; the name is what
   Discord shows after "Watching": **Kotora**. Accept the terms.
2. **Rich Presence → Art Assets** (the page may be named "Rich Presence" or "Assets"): upload the Kotora icon
   (a square PNG, 1024 × 1024 is best, at least 512 × 512) with the key **`kotora`** exactly. Kotora uses it as
   the small image, and as the large one when there is no cover (or the cover is off or the title is hidden).
   Assets can take a few minutes to appear.
3. Copy the **Application ID** (General Information). It is public, not a secret; the client secret is not
   needed and must not be used.
4. Paste the ID:
   - for everyone: into `DEFAULT_CLIENT_ID` in `core/src/discord.rs` (Kotora's own application is built in);
   - for your own copy: `[discord] client_id = "…"` in `config.toml`, which wins over the built-in one.

Covers are the https image URLs of MyAnimeList or AniList. Discord accepts an external image URL as the large
image; if a URL is not https or is over 256 characters, the icon is shown instead.
