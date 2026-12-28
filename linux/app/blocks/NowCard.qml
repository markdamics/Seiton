import QtQuick
import qs.components
import qs.services
import "../common/items.js" as Items

/// What is going on, how long it still takes, and its steps.
Panel {
    id: root

    readonly property var entry: Planner.current

    visible: entry !== null
    title: tiles ? "" : "Now"
    padding: tiles ? Theme.px(6) : Theme.px(20)

    Loader {
        width: parent.width
        active: root.entry !== null

        sourceComponent: Column {
            readonly property var entry: root.entry
            readonly property real total: Items.minutesBetween(entry.start, entry.end)
            readonly property real passed: Items.minutesBetween(entry.start, Planner.now)

            spacing: Theme.px(8)

            Item {
                width: parent.width
                height: title.height

                Label {
                    id: title

                    width: parent.width - left.width - Theme.px(16)
                    text: entry.title
                    size: 22
                    font.weight: Font.Medium
                }

                Label {
                    id: left

                    anchors.right: parent.right
                    anchors.baseline: title.baseline
                    text: Items.length(total - passed) + " left"
                    color: Theme.subtext
                }
            }

            Item {
                width: parent.width
                height: Theme.px(26)

                Label {
                    id: from

                    height: parent.height
                    text: Items.time(entry.start)
                    size: 14
                    color: Theme.subtext
                }

                Progress {
                    anchors {
                        left: from.right
                        right: to.left
                        margins: Theme.px(14)
                        verticalCenter: parent.verticalCenter
                    }
                    value: passed / total
                }

                Label {
                    id: to

                    anchors.right: parent.right
                    height: parent.height
                    text: Items.time(entry.end)
                    size: 14
                    color: Theme.subtext
                }
            }

            Line {
                visible: steps.active
            }

            Loader {
                id: steps

                width: parent.width
                active: entry.type === "task" && entry.task.steps.length > 0
                visible: active
                sourceComponent: StepList {
                    task: entry.task
                }
            }
        }
    }

    TapHandler {
        onTapped: Ui.selected = root.entry.key
        onDoubleTapped: Ui.edit(root.entry)
    }
}
