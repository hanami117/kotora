//! Settings → Appearance → Time format: the 24- or 12-hour clock (AM/PM) for every time Kotora
//! shows (Airing, Home, the "hasn't aired yet" notes, "Last checked", `kot`). The choice is a
//! process-wide switch in the core (`time::set_hour12`); `Clock::time` reads it.
//!
//! System follows the region settings, 24-hour when they say nothing:
//! - Linux: the locale (`LC_ALL`, `LC_TIME`, `LANG`), by its region (`time::locale_hour12`).
//! - macOS: the same when started from a terminal; else System Settings' own switch
//!   (`AppleICUForce24HourTime`, `AppleICUForce12HourTime`) or region (`AppleLocale`), read
//!   with `defaults` on a worker at start.
//! - Windows: the user's time format (`Control Panel\International`, `sTimeFormat`): `h` is
//!   the 12-hour clock, `H` the 24-hour one.

use std::sync::OnceLock;

use kotora_core::config::TimeFormat;
use kotora_core::time;

use crate::model::{Handle, State};

/// What the system says, once known: `Some(true)` the 12-hour clock.
static SYSTEM: OnceLock<Option<bool>> = OnceLock::new();

/// Puts `f` in force (with System, what is known of the system so far). Returns whether the
/// clock changed.
pub fn apply(f: TimeFormat) -> bool {
    let before = time::hour12();
    time::set_hour12(f.is_12h(SYSTEM.get().copied().flatten()));
    before != time::hour12()
}

/// At start (never headless): puts the saved choice in force. With System on macOS the system is
/// asked on a worker, and the pages redraw if its answer changes the clock.
pub fn start(s: &mut State, h: Handle) {
    if !needs_worker() {
        let _ = SYSTEM.set(detect());
        apply(s.prefs.time_format);
        return;
    }
    apply(s.prefs.time_format);
    std::thread::spawn(move || {
        let _ = SYSTEM.set(detect());
        h.update_if(|s, _| s.clock_changed(apply(s.prefs.time_format)));
    });
}

/// "12-hour" or "24-hour": what System means here, for the setting's note.
pub fn system_label() -> Option<&'static str> {
    SYSTEM.get().copied().flatten().map(|h12| if h12 { "12-hour" } else { "24-hour" })
}

fn needs_worker() -> bool {
    cfg!(target_os = "macos") && from_env().is_none()
}

fn from_env() -> Option<bool> {
    ["LC_ALL", "LC_TIME", "LANG"].iter().filter_map(|k| std::env::var(k).ok()).find(|v| !v.trim().is_empty()).and_then(|v| time::locale_hour12(&v))
}

/// What the system says (may block for a moment on macOS: call it off the UI thread there).
fn detect() -> Option<bool> {
    from_env().or_else(platform)
}

#[cfg(target_os = "macos")]
fn platform() -> Option<bool> {
    let read = |key: &str| {
        let out = std::process::Command::new("/usr/bin/defaults").args(["read", "-g", key]).stderr(std::process::Stdio::null()).output().ok()?;
        out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
    };
    if read("AppleICUForce24HourTime").as_deref() == Some("1") {
        return Some(false);
    }
    if read("AppleICUForce12HourTime").as_deref() == Some("1") {
        return Some(true);
    }
    read("AppleLocale").and_then(|l| time::locale_hour12(&l))
}

#[cfg(windows)]
fn platform() -> Option<bool> {
    crate::win::reg::get_string(r"Control Panel\International", "sTimeFormat").ok().flatten().and_then(|f| windows_hour12(&f))
}

#[cfg(not(any(target_os = "macos", windows)))]
fn platform() -> Option<bool> {
    None
}

/// Windows' time pattern (`h:mm:ss tt`, `HH:mm:ss`): `h` is the 12-hour clock. Quoted text
/// (`'Uhr'`) doesn't count.
#[cfg_attr(not(any(windows, test)), allow(dead_code))]
fn windows_hour12(pattern: &str) -> Option<bool> {
    let mut quoted = false;
    for c in pattern.chars() {
        match c {
            '\'' => quoted = !quoted,
            'h' if !quoted => return Some(true),
            'H' if !quoted => return Some(false),
            _ => {}
        }
    }
    None
}

impl State {
    /// Settings → Appearance → Time format: every time shown follows at once, and `config.toml`
    /// keeps it.
    pub fn set_time_format(&mut self, f: TimeFormat) {
        if self.prefs.time_format == f {
            return;
        }
        self.prefs.time_format = f;
        let changed = apply(f);
        self.clock_changed(changed);
        crate::detect::save_setting(self, "display", "time_format", kotora_core::config::quote(f.key()));
    }

    /// The clock changed: the texts made ahead of time (the Airing page's) are made again.
    pub fn clock_changed(&mut self, changed: bool) -> bool {
        if changed {
            self.airing_rebuild();
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_windows_pattern_says_its_clock() {
        assert_eq!(windows_hour12("h:mm:ss tt"), Some(true));
        assert_eq!(windows_hour12("HH:mm:ss"), Some(false));
        assert_eq!(windows_hour12("'Uhr' HH:mm"), Some(false), "quoted text doesn't count");
        assert_eq!(windows_hour12("mm:ss"), None);
    }

    /// The clock reaches the Airing page's lines, Home's "when" and `kot airing`. The switch is
    /// process-wide; this test sets it for its own thread only.
    #[test]
    fn the_time_format_changes_every_time_shown() {
        let mut s = State::fake();
        crate::airing::fake(&mut s);
        s.go(crate::model::Page::Airing);
        let (at, before) = s.airing.days.iter().flatten().find(|x| x.time.starts_with("15:")).map(|x| (x.at, x.time.clone())).unwrap();
        assert_eq!(before, "15:00");
        time::set_hour12_here(Some(true));
        assert!(s.clock_changed(true));
        let after = s.airing.days.iter().flatten().find(|x| x.at == at).unwrap().time.clone();
        let when = s.airing.when(at, s.clock());
        let kot = s.ctl_airing().iter().find(|x| x.at == at).map(|x| x.time.clone());
        let card = s.airing.cards.iter().find(|c| c.when.starts_with("Fri 3:00 PM")).map(|c| c.when.clone());
        time::set_hour12_here(None);
        assert_eq!(after, "3:00 PM");
        assert_eq!(when, "Today 3:00 PM");
        assert_eq!(kot.as_deref(), Some("3:00 PM"), "kot airing too");
        assert!(card.is_some(), "the season cards too");
        s.clock_changed(true);
        assert_eq!(s.airing.days.iter().flatten().find(|x| x.at == at).unwrap().time, "15:00");
    }
}
