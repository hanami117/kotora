// The running Kotora, over D-Bus (`app/src/bus.rs`): one method takes the requests `kot` sends,
// as JSON, and a signal says when to read the dashboard again.
import QtQuick
import org.kde.plasma.workspace.dbus as DBus

Item {
    id: kotora

    visible: false

    readonly property string service: "io.github.hanami117.kotora"
    readonly property string objectPath: "/io/github/hanami117/kotora"
    readonly property string iface: "io.github.hanami117.kotora.Control"

    readonly property bool running: watcher.registered

    // The dashboard's parts (`kotora_ctl::Dashboard`)
    property var now: null
    property list<var> rows: []
    property int queue: 0
    property real syncedAt: 0
    property bool offline: false

    // The next 7 days (`kotora_ctl::AiringItem`), read while the popup wants them
    property list<var> airing: []
    property bool wantsAiring: false

    property bool loaded: false
    property string problem: "" // why there is no list, e.g. "Not signed in."

    // Unix seconds, moving once a minute: what the countdowns count from
    property real clock: Date.now() / 1000

    // Kotora asks whether to record what plays, or what just played
    readonly property bool asks: now !== null && asksAbout(now)

    // The Watching entry that airs soonest
    readonly property var nextToAir: rows.reduce((best, r) => r.air_at > clock && (!best || r.air_at < best.air_at) ? r : best, null)

    onRunningChanged: running ? refresh() : clear()
    onWantsAiringChanged: {
        if (wantsAiring && running) {
            refresh();
        }
    }

    function clear() {
        now = null;
        rows = [];
        airing = [];
        queue = 0;
        syncedAt = 0;
        offline = false;
        loaded = false;
        problem = "";
    }

    function asksAbout(n) {
        return !n.recorded && !n.dismissed && ((n.reached === true && n.offer > 0) || (n.add ?? "") !== "");
    }

    // `onReply` gets the reply (`kotora_ctl::Reply`) as an object; a failed call comes as an error reply too
    function request(message, onReply) {
        const reply = DBus.SessionBus.asyncCall({
            service: kotora.service,
            path: kotora.objectPath,
            iface: kotora.iface,
            member: "Request",
            arguments: [JSON.stringify(message)],
            signature: "(s)"
        });
        reply.finished.connect(() => {
            let answer = { reply: "error", message: i18n("Kotora did not answer") };
            if (!reply.isError) {
                const value = reply.value;
                answer = JSON.parse(String(value !== null && typeof value === "object" && value.value !== undefined ? value.value : value));
            }
            reply.destroy(); // otherwise every reply leaks
            if (kotora.running) {
                onReply(answer);
            }
        });
    }

    function refresh() {
        request({ cmd: "dash" }, answer => {
            if (answer.reply !== "dash") {
                clear();
                problem = answer.message;
                return;
            }
            clock = Date.now() / 1000;
            // Kotora keeps what was recorded after the player closed, for its own Undo
            now = answer.now && (!answer.now.closed || asksAbout(answer.now)) ? answer.now : null;
            rows = sorted(answer.rows);
            queue = answer.queue;
            syncedAt = answer.synced_at ?? 0;
            offline = answer.offline;
            problem = "";
            loaded = true;
        });
        if (wantsAiring) {
            request({ cmd: "airing" }, answer => {
                airing = answer.items ?? [];
            });
        }
    }

    // The order of `kot`'s dashboard: ready to play, then the soonest to air, then the rest;
    // the last changed first within each
    function sorted(list) {
        const rank = r => r.on_disk ? 0 : r.air_at ? 1 : 2;
        return list.sort((a, b) => rank(a) - rank(b) || (rank(a) === 1 ? a.air_at - b.air_at : 0) || b.updated_at - a.updated_at || (a.title < b.title ? -1 : 1));
    }

    // "2d", "5h", "40m", as `kot` writes them
    function until(at) {
        const minutes = Math.floor(Math.max(0, at - clock) / 60);
        return minutes < 1 ? i18n("now") : minutes < 60 ? i18n("%1m", minutes) : minutes < 2880 ? i18n("%1h", Math.floor(minutes / 60)) : i18n("%1d", Math.floor(minutes / 1440));
    }

    function ago(at) {
        const minutes = Math.floor(Math.max(0, clock - at) / 60);
        return minutes < 1 ? i18n("just now") : minutes < 60 ? i18n("%1 min ago", minutes) : minutes < 2880 ? i18n("%1 h ago", Math.floor(minutes / 60)) : i18n("%1 d ago", Math.floor(minutes / 1440));
    }

    // Changes come as a signal; only the position of what plays is asked for
    Timer {
        interval: 10000
        running: kotora.now !== null && kotora.now.playing
        repeat: true
        onTriggered: kotora.refresh()
    }

    Timer {
        interval: 60000
        running: kotora.running
        repeat: true
        onTriggered: {
            kotora.clock = Date.now() / 1000;
            if (kotora.rows.some(r => r.air_at <= kotora.clock)) {
                kotora.refresh(); // an episode has just aired
            }
        }
    }

    DBus.DBusServiceWatcher {
        id: watcher
        busType: DBus.BusType.Session
        watchedService: kotora.service
    }

    DBus.SignalWatcher {
        enabled: kotora.running
        busType: DBus.BusType.Session
        service: kotora.service
        path: kotora.objectPath
        iface: kotora.iface

        function dbusChanged() {
            Qt.callLater(kotora.refresh);
        }
    }
}
