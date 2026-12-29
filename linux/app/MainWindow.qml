import QtQuick
import Quickshell
import qs.blocks
import qs.components
import qs.services

FloatingWindow {
    id: root

    title: "Seiton"
    implicitWidth: 1280
    implicitHeight: 800
    minimumSize: Qt.size(480, 400)
    color: Theme.alpha(Theme.background, Prefs.opacity / 100)

    readonly property bool active: content.Window.active

    onClosed: Ui.open = false

    Connections {
        target: Ui
        function onViewChanged() {
            if (Ui.view === "search")
                return;
            // Otherwise shortcuts would go on being typed into the field.
            Ui.searchText = "";
            keys.forceActiveFocus();
        }
    }

    /// Shortcuts of the window, for when no text is being typed.
    function press(event) {
        const ctrl = event.modifiers & Qt.ControlModifier;
        if (ctrl && event.key === Qt.Key_L)
            Prefs.layout = Prefs.layout === "tiles" ? "sidebar" : "tiles";
        else if (ctrl && event.key === Qt.Key_W)
            Ui.open = false;
        else if (event.key === Qt.Key_Escape)
            back();
        else if (Ui.editing || event.modifiers & (Qt.ControlModifier | Qt.AltModifier | Qt.MetaModifier))
            return false;
        else if (event.key === Qt.Key_Left)
            Ui.move(-1, 0);
        else if (event.key === Qt.Key_Right)
            Ui.move(1, 0);
        else if (event.key === Qt.Key_Up)
            Ui.move(0, -1);
        else if (event.key === Qt.Key_Down)
            Ui.move(0, 1);
        else if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter)
            Ui.edit(Ui.entry);
        else if (event.key === Qt.Key_Delete)
            remove();
        else
            return type(event.text);
        return true;
    }

    function type(key) {
        const actions = {
            "1": () => Ui.go("agenda"),
            "2": () => Ui.go("calendar"),
            "3": () => Ui.go("tasks"),
            ",": () => Ui.go("settings"),
            "/": () => {
                // In a narrow window the field is only in this view.
                Ui.go("search");
                Qt.callLater(Ui.focusSearch);
            },
            "c": () => Ui.create(),
            "h": () => Ui.move(-1, 0),
            "l": () => Ui.move(1, 0),
            "k": () => Ui.move(0, -1),
            "j": () => Ui.move(0, 1),
            "[": () => Ui.step(-1),
            "]": () => Ui.step(1),
            "t": () => Ui.showDay(Planner.today),
            "x": () => Planner.toggleDone(Ui.entry),
            "p": () => Planner.plan([Ui.entry]),
            "m": () => Planner.moveToToday([Ui.entry]),
            "u": () => Planner.dropDate([Ui.entry]),
            "v": () => {
                if (Ui.view === "calendar")
                    Prefs.month = !Prefs.month;
            },
            "g": () => {
                if (Ui.view !== "calendar")
                    Ui.go("agenda");
                Qt.callLater(Ui.chooseDay);
            },
            "d": () => {
                if (Ui.view === "tasks")
                    Ui.showDone = !Ui.showDone;
            },
            "s": () => Prefs.split = !Prefs.split
        };
        const action = actions[key];
        if (action)
            action();
        return !!action;
    }

    function back() {
        if (Ui.editing)
            Ui.editing = null;
        else if (!keys.activeFocus)
            keys.forceActiveFocus();
        else if (Ui.view === "search" || Ui.view === "settings")
            Ui.go("agenda");
        else
            Ui.selected = "";
    }

    function remove() {
        const entry = Ui.entry;
        if (!entry)
            return;
        const event = entry.occurrence?.event;
        // This can't be undone, so it takes the buttons.
        if (event && (event.repeat || event.replaces))
            Ui.say("Use the Delete button for repeating events");
        else
            Planner.remove(entry, false);
    }

    FocusScope {
        id: content

        anchors.fill: parent
        focus: true

        Keys.onPressed: event => event.accepted = root.press(event)

        Item {
            id: keys

            focus: true
        }

        // A click beside a text field leaves it.
        TapHandler {
            // The same click can have opened the editor.
            onTapped: if (!Ui.editing)
                keys.forceActiveFocus()
        }

        Loader {
            anchors.fill: parent
            sourceComponent: Prefs.layout === "tiles" ? tiles : sidebar
        }

        Component {
            id: sidebar

            SidebarLayout {}
        }

        Component {
            id: tiles

            TilesLayout {}
        }

        Loader {
            anchors.fill: parent
            active: Ui.editing !== null
            onActiveChanged: if (!active)
                keys.forceActiveFocus()

            sourceComponent: Editor {
                editing: Ui.editing
            }
        }

        Loader {
            anchors.fill: parent
            active: Ui.quickAdd && Planner.demo !== ""
            onActiveChanged: if (!active)
                keys.forceActiveFocus()

            sourceComponent: QuickAdd {}
        }

        Rectangle {
            readonly property bool offline: !Seitond.ready

            visible: Ui.message !== "" || offline
            anchors {
                horizontalCenter: parent.horizontalCenter
                bottom: parent.bottom
                bottomMargin: Theme.px(44)
            }
            width: message.width + Theme.px(28)
            height: Theme.px(50)
            radius: Theme.radius
            color: Theme.popup
            border.width: 1
            border.color: Theme.accent

            Row {
                id: message

                anchors.centerIn: parent
                spacing: Theme.px(12)

                Label {
                    readonly property string shown: parent.parent.offline ? "Seiton's background service isn't running" : Ui.message

                    height: Theme.px(38)
                    width: Math.min(implicitWidth, content.width - Theme.px(200))
                    leftPadding: Theme.px(6)
                    text: shown
                }

                Btn {
                    visible: Ui.messageAction !== "" && Seitond.ready
                    implicitHeight: Theme.px(38)
                    text: Ui.messageAction
                    onClicked: {
                        Ui.messageDone();
                        Ui.dismiss();
                    }
                }
            }
        }
    }
}
