// A cover from Kotora's own cache, or the title's first letter until Kotora has it
import QtQuick
import org.kde.kirigami as Kirigami
import org.kde.plasma.components as PlasmaComponents

Rectangle {
    id: cover

    property string path: ""
    property string title: ""

    implicitWidth: Math.round(implicitHeight * 0.7)
    implicitHeight: Kirigami.Units.gridUnit * 3
    radius: Kirigami.Units.cornerRadius
    color: Qt.alpha(Kirigami.Theme.highlightColor, 0.2)
    clip: true

    PlasmaComponents.Label {
        anchors.centerIn: parent
        visible: image.status !== Image.Ready
        text: Array.from(cover.title)[0] ?? ""
        textFormat: Text.PlainText
        font.bold: true
        opacity: 0.6
    }
    Image {
        id: image
        anchors.fill: parent
        source: cover.path !== "" ? "file://" + cover.path.split("/").map(encodeURIComponent).join("/") : ""
        sourceSize.height: height * 2
        fillMode: Image.PreserveAspectCrop
        asynchronous: true
    }
}
