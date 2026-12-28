import QtQuick
import qs.components
import qs.services

/// The steps of a task, to tick off. In two columns if there is room.
Grid {
    id: root

    required property var task

    width: parent ? parent.width : 0
    columns: width > Theme.px(520) ? 2 : 1
    columnSpacing: Theme.px(20)

    Repeater {
        model: root.task.steps

        Item {
            id: step

            required property var modelData

            width: (root.width - (root.columns - 1) * root.columnSpacing) / root.columns
            height: Math.max(Theme.px(40), name.implicitHeight + Theme.px(12))

            Accessible.role: Accessible.CheckBox
            Accessible.name: modelData.title
            Accessible.checked: modelData.done
            Accessible.onToggleAction: Planner.toggleStep(root.task, modelData.id)

            Check {
                id: box

                anchors.verticalCenter: parent.verticalCenter
                on: step.modelData.done
            }

            Label {
                id: name

                anchors {
                    left: box.right
                    leftMargin: Theme.px(14)
                    right: parent.right
                    verticalCenter: parent.verticalCenter
                }
                text: step.modelData.title
                wrapMode: Text.Wrap
                font.strikeout: step.modelData.done
            }

            HoverHandler {
                cursorShape: Qt.PointingHandCursor
            }

            TapHandler {
                onTapped: Planner.toggleStep(root.task, step.modelData.id)
            }
        }
    }
}
