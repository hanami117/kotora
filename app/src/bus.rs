//! Kotora on the session bus (Linux), for desktop widgets: the KDE panel widget in
//! `packaging/kde` and the Noctalia one in `packaging/noctalia`. A widget can't open the control
//! socket (QML has no Unix sockets), but every desktop's widgets speak D-Bus.
//!
//! No second protocol: `Request` takes the line `kot` writes on the socket (a
//! [`kotora_ctl::Request`] as JSON) and returns the line it would read back. `Changed` says that
//! what plays, the list or the queue changed, so a widget reads again without a timer.
//!
//! The bus is the user's own, as the socket is, so this opens nothing to anyone else. Until a
//! first request came nobody listens, and [`sync`] is one atomic read (as with Discord). With no
//! session bus, or the name taken, only the widgets miss out.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};

use kotora_ctl::{Reply, Request};
use zbus::object_server::SignalEmitter;

use crate::model::{Handle, State};

/// The well-known name; the object's path and interface follow from it.
pub const NAME: &str = crate::APP_ID;
pub const PATH: &str = "/io/github/hanami117/kotora";

type Answer = Arc<dyn Fn(Request) -> Reply + Send + Sync>;

struct Control {
    answer: Answer,
}

#[zbus::interface(name = "io.github.hanami117.kotora.Control")]
impl Control {
    /// Answered on a thread of its own: some requests wait for the UI thread or the network.
    async fn request(&self, request: String) -> String {
        ASKED.store(true, Ordering::Relaxed);
        let answer = self.answer.clone();
        blocking::unblock(move || kotora_ctl::answer_line(&request, &*answer)).await
    }

    #[zbus(signal)]
    async fn changed(emitter: &SignalEmitter<'_>) -> zbus::Result<()>;
}

/// A request came, so somebody wants [`Control::changed`].
static ASKED: AtomicBool = AtomicBool::new(false);
/// The thread that sends the signal, and what the last one was about.
static LINK: Mutex<Option<(Sender<()>, Option<u64>)>> = Mutex::new(None);

/// Takes the name on a thread of its own, so a slow bus never holds the start.
pub fn start(handle: Handle) {
    let (tx, rx) = mpsc::channel();
    *LINK.lock().unwrap_or_else(|e| e.into_inner()) = Some((tx, None));
    let _ = std::thread::Builder::new().name("kotora-bus".into()).spawn(move || {
        if let Err(e) = serve(Arc::new(move |req| crate::ctl::answer(&handle, req)), &rx) {
            eprintln!("kotora: not on D-Bus, so desktop widgets won't see it: {e}");
        }
    });
}

/// Serves `answer` and sends `Changed` for each message, until the sender is gone.
fn serve(answer: Answer, rx: &mpsc::Receiver<()>) -> zbus::Result<()> {
    let conn = zbus::blocking::connection::Builder::session()?.serve_at(PATH, Control { answer })?.name(NAME)?.build()?;
    let object = conn.object_server().interface::<_, Control>(PATH)?;
    while rx.recv().is_ok() {
        // Several changes at once are one piece of news.
        while rx.try_recv().is_ok() {}
        zbus::block_on(Control::changed(object.signal_emitter()))?;
    }
    Ok(())
}

/// At the end of `poll` and of every worker message (see `discord::sync`): sends `Changed` when
/// something a widget shows is different.
pub fn sync(s: &State) {
    if !ASKED.load(Ordering::Relaxed) {
        return;
    }
    let seen = fingerprint(s);
    if let Some((tx, last)) = LINK.lock().unwrap_or_else(|e| e.into_inner()).as_mut()
        && last.replace(seen) != Some(seen)
    {
        let _ = tx.send(());
    }
}

/// What a widget shows, without what moves by itself: the position of what plays and the
/// countdowns.
fn fingerprint(s: &State) -> u64 {
    let mut h = DefaultHasher::new();
    (s.has_list(), s.offline, s.queue, s.synced_at, s.airing.shows.len()).hash(&mut h);
    for e in &s.entries {
        (e.id, e.status.slug(), e.progress, e.rewatching, e.updated_at).hash(&mut h);
    }
    // The next episodes on disk (what the tray's menu compares each time too).
    crate::library::play_menu(s).hash(&mut h);
    if let Some(n) = &s.now {
        (&n.file, n.media_id(), n.episode(), n.playing, n.gone, n.reached, n.dismissed, n.recorded.as_ref().map(|r| r.episode)).hash(&mut h);
        (s.offer(), s.add_offer().map(|a| a.label())).hash(&mut h);
    }
    h.finish()
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use zbus::blocking::{Connection, Proxy};

    use super::*;

    /// The object on a private bus: a request gets the socket's answer, a bad one an error, and
    /// each piece of news is a signal. Runs only inside `dbus-run-session` with
    /// `KOTORA_PRIVATE_BUS=1` (the Linux check does this), never on the user's own bus.
    #[test]
    fn a_widget_asks_and_hears_of_changes() {
        if std::env::var_os("KOTORA_PRIVATE_BUS").is_none() {
            eprintln!("skipped: run inside dbus-run-session with KOTORA_PRIVATE_BUS=1");
            return;
        }
        let (tx, rx) = mpsc::channel();
        let served = std::thread::spawn(move || {
            serve(
                Arc::new(|req| match req {
                    // Slow, as an answer from the network is.
                    Request::Sync => {
                        std::thread::sleep(Duration::from_millis(600));
                        Reply::Done { message: "slow".into() }
                    }
                    Request::Dash => Reply::Dash(kotora_ctl::Dashboard { queue: 3, ..Default::default() }),
                    other => Reply::Error { message: format!("{other:?}"), anyway: false },
                }),
                &rx,
            )
        });
        let conn = Connection::session().unwrap();
        let proxy = Proxy::new(&conn, NAME, PATH, "io.github.hanami117.kotora.Control").unwrap();
        let ask = |p: &Proxy, line: &str| p.call::<_, _, String>("Request", &(line,));
        let started = std::time::Instant::now();
        let dash = loop {
            match ask(&proxy, r#"{"cmd":"dash"}"#) {
                Ok(text) => break text,
                Err(e) if started.elapsed() > Duration::from_secs(5) => panic!("no answer: {e}"),
                Err(_) => std::thread::sleep(Duration::from_millis(20)),
            }
        };
        assert!(dash.starts_with(r#"{"reply":"dash""#) && dash.contains(r#""queue":3"#), "{dash}");
        assert!(ask(&proxy, "nonsense").unwrap().contains("bad request"));
        // A slow answer holds up nobody else's.
        std::thread::scope(|s| {
            let slow = s.spawn(|| ask(&proxy, r#"{"cmd":"sync"}"#).unwrap());
            std::thread::sleep(Duration::from_millis(100));
            let started = std::time::Instant::now();
            ask(&proxy, r#"{"cmd":"dash"}"#).unwrap();
            assert!(started.elapsed() < Duration::from_millis(300), "{:?}", started.elapsed());
            assert!(slow.join().unwrap().contains("slow"));
        });
        let mut news = proxy.receive_signal("Changed").unwrap();
        tx.send(()).unwrap();
        assert!(news.next().is_some());
        drop(tx);
        served.join().unwrap().unwrap();
    }

    /// Only what a widget shows counts as a change, not the position of what plays.
    #[test]
    fn a_change_is_what_a_widget_would_show() {
        let mut s = State::fake();
        let before = fingerprint(&s);
        assert_eq!(fingerprint(&s), before);
        s.entries[0].progress += 1;
        let edited = fingerprint(&s);
        assert_ne!(edited, before);
        s.queue += 1;
        assert_ne!(fingerprint(&s), edited);
        let mut s = State::fake();
        s.now = Some(crate::model::fake_now());
        let before = fingerprint(&s);
        s.now.as_mut().unwrap().position = Some(17.0);
        assert_eq!(fingerprint(&s), before, "the position moves by itself");
        s.now.as_mut().unwrap().playing ^= true;
        assert_ne!(fingerprint(&s), before);
    }
}
