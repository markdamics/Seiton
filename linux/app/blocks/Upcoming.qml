import QtQuick
import qs.components
import qs.services
import "../common/items.js" as Items

/// The next day or two, in short.
Column {
    id: root

    required property string day
    property var entries: []

    width: parent ? parent.width : 0
    spacing: Prefs.layout === "tiles" ? Theme.gap : Theme.px(22)

    Repeater {
        model: [1, 2]

        Panel {
            id: panel

            required property int modelData
            readonly property string day: Items.addDays(root.day, modelData)
            readonly property var shown: Items.onDay(root.entries, day)

            title: Items.relativeDay(day, Planner.today)

            Label {
                visible: panel.shown.length === 0
                height: Theme.px(44)
                leftPadding: Theme.px(18)
                text: "Nothing planned"
                color: Theme.subtext
            }

            Repeater {
                model: panel.shown

                Item {
                    id: row

                    required property var modelData
                    required property int index

                    width: parent.width
                    height: Theme.px(Prefs.compact ? 36 : 44)

                    Line {
                        visible: row.index > 0
                    }

                    Label {
                        id: time

                        x: Theme.px(18)
                        width: Theme.px(70)
                        height: parent.height
                        text: row.modelData.allDay ? "All day" : Items.time(row.modelData.start)
                        color: row.modelData.done ? Theme.faint : Theme.accent
                    }

                    Label {
                        anchors {
                            left: time.right
                            right: parent.right
                            rightMargin: Theme.px(14)
                        }
                        height: parent.height
                        text: row.modelData.title
                        font.strikeout: row.modelData.done
                    }

                    HoverHandler {
                        cursorShape: Qt.PointingHandCursor
                    }

                    TapHandler {
                        onTapped: {
                            Ui.showDay(panel.day);
                            Ui.selected = row.modelData.key;
                        }
                    }
                }
            }
        }
    }
}
