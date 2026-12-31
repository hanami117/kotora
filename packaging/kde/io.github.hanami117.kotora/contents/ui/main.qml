import QtQuick
import org.kde.plasma.core as PlasmaCore
import org.kde.plasma.plasmoid

PlasmoidItem {
    id: root

    // Takes no panel space while Kotora is closed. Not a binding, because Plasma writes the
    // status itself whenever the popup opens or closes, which would break it.
    function updateStatus() {
        Plasmoid.status = backend.running ? PlasmaCore.Types.ActiveStatus : PlasmaCore.Types.HiddenStatus;
    }
    Component.onCompleted: updateStatus()
    onExpandedChanged: {
        if (root.expanded) {
            backend.refresh();
        } else {
            Qt.callLater(updateStatus);
        }
    }

    Plasmoid.icon: "io.github.hanami117.kotora"

    toolTipMainText: backend.now ? backend.now.title : "Kotora"
    toolTipSubText: {
        const now = backend.now;
        const next = backend.nextToAir;
        if (now) {
            const episode = now.episode ? i18n("Episode %1", now.episode) : now.file;
            const lines = [now.closed ? episode : i18n("%1 in %2", episode, now.player)];
            if (backend.asks) {
                lines.push(now.add || i18n("Update to episode %1", now.offer));
            }
            return lines.join("\n");
        }
        return next ? i18n("%1, episode %2: %3", next.title, next.progress + 1, next.air_slot) : backend.problem;
    }

    Plasmoid.contextualActions: [
        PlasmaCore.Action {
            text: i18n("Open Kotora")
            icon.name: "io.github.hanami117.kotora"
            enabled: backend.running
            onTriggered: backend.request({ cmd: "show" }, () => {})
        },
        PlasmaCore.Action {
            text: i18n("Sync Now")
            icon.name: "view-refresh"
            enabled: backend.loaded && !backend.offline
            onTriggered: backend.request({ cmd: "sync" }, () => {})
        },
        PlasmaCore.Action {
            text: i18n("Quit Kotora")
            icon.name: "application-exit"
            enabled: backend.running
            onTriggered: backend.request({ cmd: "quit" }, () => {})
        }
    ]

    Kotora {
        id: backend
        wantsAiring: root.expanded
        onRunningChanged: {
            if (!running) {
                root.expanded = false;
            }
            Qt.callLater(root.updateStatus);
        }
    }

    compactRepresentation: PanelLine {
        applet: root
        kotora: backend
    }

    fullRepresentation: Details {
        applet: root
        kotora: backend
    }
}
