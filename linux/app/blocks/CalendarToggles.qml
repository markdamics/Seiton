import QtQuick
import qs.components
import qs.services

/// Which calendars to show, and whether to show tasks among events.
Panel {
    id: root

    title: ""

    Label {
        x: Theme.px(16)
        height: Theme.px(34)
        text: "Calendars"
        size: 14
        color: Theme.faint
    }

    Repeater {
        model: Planner.calendars.concat([null])

        Item {
            id: row

            required property var modelData
            readonly property bool on: modelData ? modelData.visible : Prefs.showTasks

            width: parent.width
            height: Theme.px(44)

            function flip() {
                if (modelData)
                    Planner.update("calendar", modelData, after => after.visible = !after.visible);
                else
                    Prefs.showTasks = !Prefs.showTasks;
            }

            Rectangle {
                x: Theme.px(16)
                anchors.verticalCenter: parent.verticalCenter
                width: Theme.px(10)
                height: width
                radius: 3
                color: Theme.calendarText(row.modelData?.color ?? "")
            }

            Label {
                x: Theme.px(40)
                width: parent.width - x - Theme.px(70)
                height: parent.height
                text: row.modelData?.name ?? "Tasks"
            }

            Toggle {
                anchors {
                    right: parent.right
                    rightMargin: Theme.px(16)
                    verticalCenter: parent.verticalCenter
                }
                on: row.on
                label: "Show " + (row.modelData?.name ?? "tasks")
                onToggled: row.flip()
            }
        }
    }
}
