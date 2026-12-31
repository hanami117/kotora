// What sits in the panel: what plays, else what airs next, else only the icon
import QtQuick
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import org.kde.plasma.components as PlasmaComponents
import org.kde.plasma.core as PlasmaCore
import org.kde.plasma.plasmoid

MouseArea {
    id: line

    required property PlasmoidItem applet
    required property Kotora kotora

    readonly property bool vertical: Plasmoid.formFactor === PlasmaCore.Types.Vertical
    readonly property var now: kotora.now
    readonly property var next: kotora.nextToAir
    property bool wasExpanded: false

    // The title is cut when long, the end never is
    readonly property string title: now ? now.title : next ? next.title : ""
    readonly property string rest: {
        if (now) {
            const episode = now.episode ? " " + now.episode : "";
            return now.recorded ? episode + " ✓" : kotora.asks || now.closed || now.percent === undefined ? episode : `${episode} · ${now.percent}%`;
        }
        return next ? ` ${next.progress + 1} · ${kotora.until(next.air_at)}` : "";
    }

    Layout.minimumWidth: vertical ? 0 : content.implicitWidth + 2 * Kirigami.Units.smallSpacing
    Layout.maximumWidth: vertical ? Infinity : Layout.minimumWidth
    Layout.minimumHeight: vertical ? width : 0
    Layout.maximumHeight: vertical ? width : Infinity

    acceptedButtons: Qt.LeftButton | Qt.MiddleButton
    activeFocusOnTab: true

    Accessible.role: Accessible.Button
    Accessible.name: applet.toolTipMainText
    Accessible.description: applet.toolTipSubText
    Accessible.onPressAction: toggle()
    Keys.onReturnPressed: toggle()
    Keys.onEnterPressed: toggle()
    Keys.onSpacePressed: toggle()

    function toggle() {
        applet.expanded = !applet.expanded;
    }

    // Pressing outside the popup already closes it, so remember how it was
    onPressed: wasExpanded = applet.expanded
    onClicked: mouse => {
        if (mouse.button === Qt.LeftButton) {
            applet.expanded = !wasExpanded;
        } else {
            applet.expanded = false;
            kotora.request({ cmd: "show" }, () => {});
        }
    }

    RowLayout {
        id: content

        anchors.centerIn: parent
        spacing: Kirigami.Units.smallSpacing

        Kirigami.Icon {
            Layout.preferredWidth: Kirigami.Units.iconSizes.small
            Layout.preferredHeight: Kirigami.Units.iconSizes.small
            source: !line.now ? "io.github.hanami117.kotora" : line.now.playing ? "media-playback-start" : "media-playback-pause"
            visible: !confirm.visible
        }
        // One click records the episode. No ToolTip: inside a panel it opens over the button and
        // takes its clicks; the widget's own says what the button does.
        PlasmaComponents.ToolButton {
            id: confirm
            visible: line.kotora.asks && !line.vertical
            icon.name: "checkmark"
            icon.color: Kirigami.Theme.positiveTextColor
            text: line.now?.add || (line.now?.offer ? i18n("Update to episode %1", line.now.offer) : "")
            display: PlasmaComponents.AbstractButton.IconOnly
            onClicked: line.kotora.request({ cmd: "confirm" }, answer => {
                if (answer.reply === "error") {
                    line.applet.expanded = true; // the popup says what is wrong
                }
                line.kotora.refresh();
            })
        }
        PlasmaComponents.Label {
            Layout.maximumWidth: Kirigami.Units.gridUnit * 11
            visible: text !== "" && !line.vertical
            text: line.title
            textFormat: Text.PlainText
            elide: Text.ElideRight
            color: line.kotora.asks ? Kirigami.Theme.positiveTextColor : Kirigami.Theme.textColor
            opacity: line.now ? 1 : 0.75
        }
        PlasmaComponents.Label {
            Layout.leftMargin: -content.spacing
            visible: text !== "" && !line.vertical
            text: line.rest
            textFormat: Text.PlainText
            color: line.kotora.asks ? Kirigami.Theme.positiveTextColor : Kirigami.Theme.textColor
            opacity: line.now ? 1 : 0.75
            font.features: { "tnum": 1 }
        }
    }
}
