// One episode of the next 7 days
import QtQuick
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import org.kde.plasma.components as PlasmaComponents

RowLayout {
    id: row

    required property var item // kotora_ctl::AiringItem
    required property Kotora kotora

    spacing: Kirigami.Units.largeSpacing

    Cover {
        path: row.item?.cover ?? ""
        title: row.item?.title ?? ""
    }
    ColumnLayout {
        Layout.fillWidth: true
        spacing: 2

        PlasmaComponents.Label {
            Layout.fillWidth: true
            text: row.item?.title ?? ""
            textFormat: Text.PlainText
            elide: Text.ElideRight
        }
        PlasmaComponents.Label {
            Layout.fillWidth: true
            text: {
                const behind = row.item?.behind ?? 0;
                const episode = i18n("Episode %1", row.item?.episode ?? 0);
                return behind > 0 ? i18np("%2 · %1 episode to watch first", "%2 · %1 episodes to watch first", behind, episode) : episode;
            }
            elide: Text.ElideRight
            font: Kirigami.Theme.smallFont
            opacity: 0.75
        }
    }
    ColumnLayout {
        spacing: 2

        PlasmaComponents.Label {
            Layout.alignment: Qt.AlignRight
            text: `${row.item?.day ?? ""} ${row.item?.time ?? ""}`
        }
        PlasmaComponents.Label {
            Layout.alignment: Qt.AlignRight
            text: i18n("in %1", row.kotora.until(row.item?.at ?? 0))
            font: Kirigami.Theme.smallFont
            opacity: 0.75
        }
    }
}
