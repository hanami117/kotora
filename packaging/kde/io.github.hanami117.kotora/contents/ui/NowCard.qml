// What plays, and Kotora's question about it
import QtQuick
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import org.kde.plasma.components as PlasmaComponents

RowLayout {
    id: card

    required property Kotora kotora
    readonly property var now: kotora.now

    signal send(var message)

    // Seconds as "16:08" or "1:02:03"
    function time(seconds) {
        const pad = n => String(n).padStart(2, "0");
        const h = Math.floor(seconds / 3600);
        const m = Math.floor(seconds / 60) % 60;
        return h > 0 ? `${h}:${pad(m)}:${pad(seconds % 60)}` : `${m}:${pad(seconds % 60)}`;
    }

    spacing: Kirigami.Units.largeSpacing

    Cover {
        Layout.alignment: Qt.AlignTop
        implicitHeight: Kirigami.Units.gridUnit * 5
        path: card.now?.cover ?? ""
        title: card.now?.title ?? ""
    }
    ColumnLayout {
        Layout.fillWidth: true
        spacing: Kirigami.Units.smallSpacing

        PlasmaComponents.Label {
            Layout.fillWidth: true
            text: card.now?.title ?? ""
            textFormat: Text.PlainText
            font.bold: true
            wrapMode: Text.Wrap
            maximumLineCount: 2
            elide: Text.ElideRight
        }
        PlasmaComponents.Label {
            Layout.fillWidth: true
            text: {
                const n = card.now;
                if (!n) {
                    return "";
                }
                return [
                    n.episode ? i18n("Episode %1", n.episode) : "",
                    n.closed ? i18n("Player closed") : n.playing ? n.player : i18n("%1, paused", n.player),
                    !n.closed && n.duration > 0 ? `${card.time(n.position ?? 0)} / ${card.time(n.duration)}` : ""
                ].filter(Boolean).join(" · ");
            }
            textFormat: Text.PlainText
            elide: Text.ElideRight
            font: Kirigami.Theme.smallFont
            opacity: 0.75
        }
        PlasmaComponents.ProgressBar {
            Layout.fillWidth: true
            visible: card.now?.percent !== undefined && !card.now.closed
            to: 100
            value: card.now?.percent ?? 0
        }
        PlasmaComponents.Label {
            Layout.fillWidth: true
            visible: text !== ""
            text: card.now?.recorded ? i18n("Episode %1 recorded", card.now.recorded) : card.kotora.asks ? card.now.note ?? "" : ""
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            font: Kirigami.Theme.smallFont
            color: card.now?.recorded ? Kirigami.Theme.positiveTextColor : Kirigami.Theme.textColor
        }
        RowLayout {
            visible: card.kotora.asks
            spacing: Kirigami.Units.smallSpacing

            PlasmaComponents.Button {
                icon.name: "checkmark"
                text: card.now?.add || i18n("Update to episode %1", card.now?.offer ?? 0)
                onClicked: card.send({ cmd: "confirm" })
            }
            PlasmaComponents.ToolButton {
                text: i18n("Not now")
                onClicked: card.send({ cmd: "dismiss" })
            }
        }
    }
}
