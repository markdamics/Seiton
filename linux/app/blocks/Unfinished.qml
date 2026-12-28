import QtQuick
import qs.components
import qs.services

/// Tasks planned for earlier days that aren't done, and what can be done about
/// them: with the selected one, or else with all.
Panel {
    id: root

    readonly property var tasks: Planner.unfinished
    readonly property var selected: tasks.find(e => e.key === Ui.selected) ?? null
    readonly property var chosen: selected ? [selected] : tasks

    visible: tasks.length > 0
    title: "Unfinished"
    hint: "From earlier days"
    entries: tasks

    EntryList {
        rows: root.tasks
    }

    Item {
        width: parent.width
        height: actions.height

        Line {}

        Flow {
            id: actions

            x: Theme.px(18)
            width: parent.width - 2 * x
            topPadding: Theme.px(10)
            bottomPadding: Theme.px(10)
            spacing: Theme.px(8)

            Label {
                width: Math.min(implicitWidth, actions.width)
                height: Theme.px(34)
                rightPadding: Theme.px(6)
                text: root.chosen.length === 1 ? root.chosen[0].title : "All " + root.chosen.length
                size: 14
                color: Theme.subtext
            }

            component Action: Btn {
                implicitHeight: Theme.px(34)
                textSize: 14
            }

            Action {
                text: "Move to today"
                onClicked: Planner.moveToToday(root.chosen)
            }

            Action {
                text: "First free time"
                onClicked: Planner.plan(root.chosen)
            }

            Action {
                text: "Drop the date"
                onClicked: Planner.dropDate(root.chosen)
            }
        }
    }
}
