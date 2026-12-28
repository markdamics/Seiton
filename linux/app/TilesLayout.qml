import QtQuick
import qs.blocks
import qs.components
import qs.services
import "common/items.js" as Items

Item {
    id: root

    readonly property bool narrow: width < Theme.px(980)
    readonly property var hints: {
        const move = [["h j k l", "move"]], act = [["x", "done"], ["p", "plan"], ["Enter", "edit"]];
        return ({
                agenda: move.concat(act, [["[ ]", "day"], ["t", "today"]]),
                calendar: move.concat([["[ ]", Prefs.month ? "month" : "week"], ["v", Prefs.month ? "week view" : "month view"], ["g", "go to"], ["Enter", "edit"]]),
                tasks: [["j k", "move"]].concat(act, [["d", "open or done"]]),
                search: [["Up Down", "move"], ["Enter", "edit"], ["Esc", "back"]],
                settings: [["Esc", "back"]]
            })[Ui.view].concat([["c", "create"], ["Ctrl+L", "sidebar layout"]]);
    }

    Item {
        id: header

        x: Theme.gap
        y: Theme.gap
        width: parent.width - 2 * x
        height: Theme.control

        Row {
            id: places

            spacing: Theme.px(6)

            Logo {
                height: Theme.control
                symbolOnly: true
            }

            Repeater {
                model: [["agenda", "Agenda"], ["calendar", "Calendar"], ["tasks", "Tasks"]]

                Btn {
                    required property var modelData
                    required property int index

                    on: Ui.view === modelData[0]
                    text: index + 1 + (root.narrow ? "" : " " + modelData[1])
                    icon: root.narrow ? modelData[0] : ""
                    onClicked: Ui.go(modelData[0])
                }
            }

            DayButtons {}
        }

        Btn {
            readonly property var entry: Planner.current
            readonly property real space: actions.x - places.width - Theme.px(24)

            visible: entry !== null && space > Theme.px(160)
            x: places.width + Theme.px(12) + (space - width) / 2
            width: Math.min(implicitWidth, space)
            flat: true
            icon: "clock"
            text: entry ? entry.title + ", " + Items.length(Items.minutesBetween(Planner.now, entry.end)) + " left" : ""
            onClicked: {
                Ui.showDay(Planner.today);
                Ui.go("agenda");
                Ui.selected = entry.key;
            }
        }

        Row {
            id: actions

            anchors.right: parent.right
            spacing: Theme.px(6)

            SearchField {
                width: Theme.px(Ui.view === "search" ? 280 : 170)
            }

            Btn {
                icon: "plus"
                text: root.narrow ? "" : "Create new"
                Accessible.name: "Create new"
                primary: true
                onClicked: Ui.create()
            }

            Btn {
                icon: "settings"
                Accessible.name: "Settings"
                on: Ui.view === "settings"
                onClicked: Ui.go("settings")
            }
        }
    }

    ViewLoader {
        x: Theme.gap
        width: parent.width - 2 * x
        anchors {
            top: header.bottom
            topMargin: Theme.gap
            bottom: footer.top
            bottomMargin: Theme.px(8)
        }
    }

    Row {
        id: footer

        x: Theme.gap + Theme.px(4)
        anchors {
            bottom: parent.bottom
            bottomMargin: Theme.px(8)
        }
        spacing: Theme.px(8)

        Repeater {
            model: root.hints

            Row {
                id: hint

                required property var modelData

                spacing: Theme.px(8)

                KeyHint {
                    text: hint.modelData[0]
                }

                Label {
                    height: parent.height
                    text: hint.modelData[1]
                    size: 13
                    color: Theme.subtext
                    rightPadding: Theme.px(10)
                }
            }
        }
    }
}
