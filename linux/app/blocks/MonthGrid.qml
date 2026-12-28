import QtQuick
import qs.components
import qs.services
import "../common/items.js" as Items

/// The weeks of a month below each other, with as much of each day as fits.
Rectangle {
    id: root

    /// Any day in the month.
    required property string month
    required property string first
    /// The entries of each day.
    required property var columns

    readonly property int weeks: Math.ceil(columns.length / 7)
    // Whole pixels, or borders would be cut off.
    readonly property int cellWidth: Math.floor((width - 2) / 7)
    readonly property int cellHeight: Math.floor((height - names.height - 2) / weeks)
    readonly property int line: Theme.px(24)
    /// How many entries fit in a day.
    readonly property int room: Math.max(1, Math.floor((cellHeight - Theme.px(32)) / line))

    radius: Theme.radius
    color: Theme.panel
    border.width: 1
    border.color: Theme.border

    function showDay(day) {
        Ui.showDay(day);
        Ui.go("agenda");
    }

    Row {
        id: names

        x: 1
        y: 1

        Repeater {
            model: 7

            Label {
                required property int index

                width: root.cellWidth
                height: Theme.px(34)
                leftPadding: Theme.px(10)
                text: Items.weekday(Items.addDays(root.first, index)).slice(0, 3)
                size: 13
                color: Theme.subtext
            }
        }
    }

    Repeater {
        model: root.columns

        Item {
            id: cell

            required property var modelData
            required property int index
            readonly property string day: Items.addDays(root.first, index)
            readonly property bool isToday: day === Planner.today
            readonly property bool inMonth: day.slice(0, 7) === root.month.slice(0, 7)
            /// The last line says how many more there are.
            readonly property int shown: modelData.length > root.room ? root.room - 1 : modelData.length

            x: 1 + index % 7 * root.cellWidth
            y: 1 + names.height + Math.floor(index / 7) * root.cellHeight
            width: root.cellWidth
            height: root.cellHeight

            // On an empty place, a new event on that day.
            TapHandler {
                onTapped: Ui.selected = ""
                onDoubleTapped: Ui.editing = {
                    type: "event",
                    before: null,
                    start: cell.day + "T" + Planner.settings.day_start.slice(0, 5)
                }
            }

            Rectangle {
                width: parent.width
                height: 1
                color: Theme.line
            }

            Rectangle {
                visible: cell.index % 7 > 0
                width: 1
                height: parent.height
                color: Theme.line
            }

            Rectangle {
                x: Theme.px(4)
                y: Theme.px(4)
                width: Math.max(Theme.px(26), number.implicitWidth + Theme.px(12))
                height: Theme.px(24)
                radius: Theme.innerRadius
                color: cell.isToday ? Theme.accent : hover.hovered ? Theme.alpha(Theme.selected, 0.6) : "transparent"

                Accessible.role: Accessible.Button
                Accessible.name: Items.longDay(cell.day)
                Accessible.onPressAction: root.showDay(cell.day)

                Label {
                    id: number

                    anchors.centerIn: parent
                    text: Items.at(cell.day).getDate()
                    size: 13
                    color: cell.isToday ? Theme.accentText : cell.inMonth ? Theme.text : Theme.faint
                    font.weight: cell.isToday ? Font.DemiBold : Font.Normal
                }

                HoverHandler {
                    id: hover

                    cursorShape: Qt.PointingHandCursor
                }

                TapHandler {
                    gesturePolicy: TapHandler.ReleaseWithinBounds
                    onTapped: root.showDay(cell.day)
                }
            }

            Column {
                x: Theme.px(4)
                y: Theme.px(30)
                width: parent.width - 2 * x
                spacing: Theme.px(2)
                opacity: cell.inMonth ? 1 : 0.6

                Repeater {
                    model: cell.modelData.slice(0, cell.shown)

                    GridEntry {
                        required property var modelData

                        entry: modelData
                        width: parent.width
                        height: root.line - parent.spacing
                    }
                }

                Label {
                    visible: cell.shown < cell.modelData.length
                    width: parent.width
                    height: root.line - parent.spacing
                    leftPadding: Theme.px(8)
                    text: cell.modelData.length - cell.shown + (cell.shown ? " more" : " items")
                    size: 12
                    // The selected one can be among them.
                    color: cell.modelData.slice(cell.shown).some(e => e.key === Ui.selected) ? Theme.accent : Theme.subtext

                    HoverHandler {
                        cursorShape: Qt.PointingHandCursor
                    }

                    TapHandler {
                        gesturePolicy: TapHandler.ReleaseWithinBounds
                        onTapped: root.showDay(cell.day)
                    }
                }
            }
        }
    }
}
