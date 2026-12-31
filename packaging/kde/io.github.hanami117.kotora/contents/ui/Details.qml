// The popup: what plays, the Watching list, and the next 7 days
import QtQuick
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import org.kde.plasma.components as PlasmaComponents
import org.kde.plasma.extras as PlasmaExtras
import org.kde.plasma.plasmoid

PlasmaExtras.Representation {
    id: details

    required property PlasmoidItem applet
    required property Kotora kotora

    Layout.minimumWidth: Kirigami.Units.gridUnit * 22
    Layout.preferredWidth: Kirigami.Units.gridUnit * 26
    Layout.minimumHeight: Kirigami.Units.gridUnit * 24
    Layout.preferredHeight: Kirigami.Units.gridUnit * 32

    collapseMarginsHint: true

    // Sends a request and says how it went. `undo` turns a successful reply into the request that takes it back.
    function send(message, undo) {
        kotora.request(message, answer => {
            notice.retry = answer.anyway === true ? Object.assign({}, message, { anyway: true }) : null;
            notice.undo = answer.reply !== "error" && undo ? undo(answer) : null;
            notice.type = answer.reply !== "error" ? Kirigami.MessageType.Positive : notice.retry ? Kirigami.MessageType.Warning : Kirigami.MessageType.Error;
            notice.text = answer.message ?? (answer.entry ? i18n("%1 is now at episode %2", answer.entry.title, answer.entry.progress) : "");
            notice.visible = notice.text !== "";
            kotora.refresh();
        });
    }

    function plusOne(anime) {
        // By id: two anime can share a title
        send({ cmd: "plus_one", title: "#" + anime.id }, answer => {
            // Completing an anime changes more than its progress; that is undone in Kotora's window
            return answer.entry?.status === "Watching" ? { cmd: "set", title: "#" + anime.id, progress: anime.progress } : null;
        });
    }

    Connections {
        target: details.applet
        function onExpandedChanged() {
            notice.visible = false;
        }
    }

    header: PlasmaExtras.PlasmoidHeading {
        contentItem: RowLayout {
            spacing: Kirigami.Units.smallSpacing

            PlasmaExtras.Heading {
                Layout.fillWidth: true
                Layout.leftMargin: Kirigami.Units.smallSpacing
                level: 1
                text: "Kotora"
            }
            PlasmaComponents.ToolButton {
                icon.name: "window"
                text: i18n("Open")
                onClicked: {
                    details.applet.expanded = false;
                    details.kotora.request({ cmd: "show" }, () => {});
                }
            }
        }
    }

    contentItem: ColumnLayout {
        spacing: Kirigami.Units.smallSpacing

        Kirigami.InlineMessage {
            id: notice

            property var retry: null
            property var undo: null

            Layout.fillWidth: true
            Layout.margins: Kirigami.Units.smallSpacing
            showCloseButton: true
            actions: [
                Kirigami.Action {
                    visible: notice.retry !== null
                    text: i18n("Mark anyway")
                    onTriggered: details.send(notice.retry)
                },
                Kirigami.Action {
                    visible: notice.undo !== null
                    icon.name: "edit-undo"
                    text: i18n("Undo")
                    onTriggered: details.send(notice.undo)
                }
            ]
        }

        NowCard {
            Layout.fillWidth: true
            Layout.margins: Kirigami.Units.largeSpacing
            visible: details.kotora.now !== null
            kotora: details.kotora
            onSend: message => details.send(message)
        }

        PlasmaComponents.TabBar {
            id: tabs
            Layout.fillWidth: true
            enabled: details.kotora.loaded

            PlasmaComponents.TabButton {
                text: details.kotora.loaded ? i18n("Watching (%1)", details.kotora.rows.length) : i18n("Watching")
            }
            PlasmaComponents.TabButton {
                text: i18n("Next 7 days")
            }
        }

        StackLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            currentIndex: tabs.currentIndex

            PlasmaComponents.ScrollView {
                PlasmaComponents.ScrollBar.horizontal.policy: PlasmaComponents.ScrollBar.AlwaysOff

                List {
                    id: watching
                    model: details.kotora.rows.length
                    empty: i18n("Nothing on your Watching list")
                    problem: details.kotora.problem
                    delegate: AnimeRow {
                        required property int index
                        width: watching.width - watching.leftMargin - watching.rightMargin
                        anime: details.kotora.rows[index]
                        kotora: details.kotora
                        onPlayNext: details.send({ cmd: "next", title: "#" + anime.id })
                        onPlusOne: details.plusOne(anime)
                    }
                }
            }
            PlasmaComponents.ScrollView {
                PlasmaComponents.ScrollBar.horizontal.policy: PlasmaComponents.ScrollBar.AlwaysOff

                List {
                    id: airing
                    model: details.kotora.airing.length
                    empty: i18n("Nothing airs in the next 7 days")
                    problem: details.kotora.problem
                    delegate: AiringRow {
                        required property int index
                        width: airing.width - airing.leftMargin - airing.rightMargin
                        item: details.kotora.airing[index]
                        kotora: details.kotora
                    }
                }
            }
        }
    }

    // Just a count as the model: rows then update in place and the list keeps its position
    component List: ListView {
        id: list

        property string empty: ""
        property string problem: ""

        clip: true
        reuseItems: true
        topMargin: Kirigami.Units.smallSpacing
        bottomMargin: Kirigami.Units.smallSpacing
        leftMargin: Kirigami.Units.largeSpacing
        rightMargin: Kirigami.Units.largeSpacing
        spacing: Kirigami.Units.largeSpacing

        PlasmaExtras.PlaceholderMessage {
            anchors.centerIn: parent
            width: parent.width - Kirigami.Units.gridUnit * 4
            visible: list.count === 0 && (details.kotora.loaded || list.problem !== "")
            text: list.problem || list.empty
        }
    }

    footer: PlasmaExtras.PlasmoidHeading {
        position: PlasmaComponents.ToolBar.Footer
        contentItem: RowLayout {
            spacing: Kirigami.Units.smallSpacing

            PlasmaComponents.Label {
                Layout.fillWidth: true
                Layout.leftMargin: Kirigami.Units.smallSpacing
                elide: Text.ElideRight
                opacity: 0.75
                text: {
                    const k = details.kotora;
                    const waiting = k.queue > 0 ? i18np("%1 change waiting to sync", "%1 changes waiting to sync", k.queue) : "";
                    if (k.offline) {
                        return waiting !== "" ? i18n("Offline, %1", waiting) : i18n("Offline");
                    }
                    return waiting || (k.syncedAt > 0 ? i18n("Synced %1", k.ago(k.syncedAt)) : "");
                }
            }
            PlasmaComponents.ToolButton {
                icon.name: "view-refresh"
                text: i18n("Sync")
                enabled: details.kotora.loaded && !details.kotora.offline
                onClicked: details.kotora.request({ cmd: "sync" }, () => details.kotora.refresh())
            }
        }
    }
}
