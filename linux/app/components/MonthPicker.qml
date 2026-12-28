import QtQuick
import qs.services
import "../common/items.js" as Items

/// The days of a month, to choose one. Works with the arrow keys too: Page Up
/// and Page Down change the month, and with Shift the year.
FocusScope {
    id: root

    /// The day that Enter chooses. Its month is the one shown.
    property string cursor: Planner.today
    /// The day chosen before, if any.
    property string day

    readonly property var month: Items.monthDays(cursor, Planner.settings.week_start)
    readonly property int cell: Theme.px(38)

    signal chosen(string day)

    implicitWidth: 7 * cell
    // Room for six weeks, so that nothing moves from month to month.
    implicitHeight: header.height + names.height + 6 * cell

    function show(day) {
        root.day = day;
        cursor = day || Planner.today;
    }

    Keys.onPressed: event => {
        const months = event.modifiers & Qt.ShiftModifier ? 12 : 1;
        const moved = ({
                [Qt.Key_Left]: () => Items.addDays(cursor, -1),
                [Qt.Key_Right]: () => Items.addDays(cursor, 1),
                [Qt.Key_Up]: () => Items.addDays(cursor, -7),
                [Qt.Key_Down]: () => Items.addDays(cursor, 7),
                [Qt.Key_PageUp]: () => Items.addMonths(cursor, -months),
                [Qt.Key_PageDown]: () => Items.addMonths(cursor, months),
                [Qt.Key_Home]: () => Planner.today
            })[event.key];
        if (moved)
            cursor = moved();
        else if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter)
            chosen(cursor);
        else
            return;
        event.accepted = true;
    }

    Item {
        id: header

        width: parent.width
        height: Theme.px(40)

        component Step: Btn {
            required property int months

            implicitWidth: Theme.px(32)
            implicitHeight: Theme.px(32)
            flat: true
            textSize: 18
            onClicked: root.cursor = Items.addMonths(root.cursor, months)
        }

        Row {
            Step {
                months: -12
                text: "«"
                Accessible.name: "Previous year"
            }

            Step {
                months: -1
                text: "‹"
                Accessible.name: "Previous month"
            }
        }

        Label {
            anchors.horizontalCenter: parent.horizontalCenter
            height: Theme.px(32)
            text: Items.monthName(root.cursor).slice(0, 3) + " " + root.cursor.slice(0, 4)
            font.weight: Font.Medium
        }

        Row {
            anchors.right: parent.right

            Step {
                months: 1
                text: "›"
                Accessible.name: "Next month"
            }

            Step {
                months: 12
                text: "»"
                Accessible.name: "Next year"
            }
        }
    }

    Row {
        id: names

        y: header.height

        Repeater {
            model: root.month.slice(0, 7)

            Label {
                required property string modelData

                width: root.cell
                height: Theme.px(24)
                horizontalAlignment: Text.AlignHCenter
                text: Items.weekday(modelData).slice(0, 2)
                size: 13
                color: Theme.faint
            }
        }
    }

    Grid {
        y: names.y + names.height
        columns: 7

        Repeater {
            model: root.month

            Rectangle {
                id: box

                required property string modelData
                readonly property bool inMonth: modelData.slice(0, 7) === root.cursor.slice(0, 7)
                readonly property bool chosen: modelData === root.day

                width: root.cell
                height: root.cell
                radius: Theme.innerRadius
                color: chosen ? Theme.accent : hover.hovered ? Theme.alpha(Theme.selected, 0.6) : "transparent"
                border.width: modelData === root.cursor ? 2 : 0
                border.color: chosen ? Theme.text : Theme.accent

                Accessible.role: Accessible.Button
                Accessible.name: Items.longDay(modelData)
                Accessible.onPressAction: root.chosen(modelData)

                Label {
                    anchors.centerIn: parent
                    text: Items.at(box.modelData).getDate()
                    color: box.chosen ? Theme.accentText : box.modelData === Planner.today ? Theme.accent : box.inMonth ? Theme.text : Theme.faint
                    font.weight: box.modelData === Planner.today ? Font.Bold : Font.Normal
                    opacity: box.inMonth ? 1 : 0.6
                }

                HoverHandler {
                    id: hover

                    cursorShape: Qt.PointingHandCursor
                }

                TapHandler {
                    onTapped: root.chosen(box.modelData)
                }
            }
        }
    }
}
