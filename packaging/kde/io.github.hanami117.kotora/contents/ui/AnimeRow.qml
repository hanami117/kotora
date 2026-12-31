// One anime of the Watching list: progress, what comes next, play and +1
import QtQuick
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import org.kde.plasma.components as PlasmaComponents

RowLayout {
    id: row

    required property var anime // kotora_ctl::DashRow
    required property Kotora kotora

    readonly property int nextEpisode: (anime?.progress ?? 0) + 1
    readonly property bool finished: anime?.episodes > 0 && anime.progress >= anime.episodes

    signal playNext
    signal plusOne

    spacing: Kirigami.Units.largeSpacing

    Cover {
        path: row.anime?.cover ?? ""
        title: row.anime?.title ?? ""
    }
    ColumnLayout {
        Layout.fillWidth: true
        spacing: 2

        PlasmaComponents.Label {
            Layout.fillWidth: true
            text: row.anime?.title ?? ""
            textFormat: Text.PlainText
            elide: Text.ElideRight
        }
        RowLayout {
            Layout.fillWidth: true
            spacing: Kirigami.Units.smallSpacing

            PlasmaComponents.ProgressBar {
                Layout.fillWidth: true
                visible: row.anime?.episodes > 0
                to: row.anime?.episodes ?? 1
                value: row.anime?.progress ?? 0
            }
            PlasmaComponents.Label {
                text: row.anime?.episodes > 0 ? `${row.anime.progress} / ${row.anime.episodes}` : i18n("Episode %1", row.anime?.progress ?? 0)
                font: Kirigami.Theme.smallFont
                opacity: 0.75
            }
        }
        PlasmaComponents.Label {
            Layout.fillWidth: true
            visible: text !== ""
            text: {
                const a = row.anime;
                if (!a || row.finished) {
                    return "";
                }
                return a.on_disk ? i18n("Episode %1 is ready to play", row.nextEpisode)
                    : a.aired ? i18n("Episode %1 is out", row.nextEpisode)
                    : a.air_at ? i18n("Episode %1 on %2, in %3", row.nextEpisode, a.air_slot, row.kotora.until(a.air_at))
                    : "";
            }
            elide: Text.ElideRight
            font: Kirigami.Theme.smallFont
            color: row.anime?.on_disk ? Kirigami.Theme.positiveTextColor : Kirigami.Theme.textColor
            opacity: row.anime?.on_disk ? 1 : 0.75
        }
    }
    PlasmaComponents.ToolButton {
        id: play
        visible: row.anime?.on_disk === true
        icon.name: "media-playback-start"
        text: i18n("Play episode %1", row.nextEpisode)
        display: PlasmaComponents.AbstractButton.IconOnly
        onClicked: row.playNext()
        PlasmaComponents.ToolTip {
            text: play.text
        }
    }
    PlasmaComponents.ToolButton {
        id: plus
        enabled: !row.finished
        text: "+1"
        Accessible.name: tip.text
        onClicked: row.plusOne()
        PlasmaComponents.ToolTip {
            id: tip
            text: i18n("Mark episode %1 as watched", row.nextEpisode)
        }
    }
}
