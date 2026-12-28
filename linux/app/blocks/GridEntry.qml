import QtQuick
import qs.components
import qs.services
import "../common/items.js" as Items

/// A task or an event in the calendar.
Rectangle {
    id: root

    property var entry
    readonly property bool now: Planner.current?.key === entry.key
    readonly property bool selected: Ui.selected === entry.key
    readonly property color ink: now ? Theme.accentText : entry.type === "task" ? Theme.text : Theme.calendarText(entry.color)

    radius: Theme.innerRadius
    color: now ? Theme.accent : Theme.calendarFill(entry.color)
    border.width: selected ? 2 : 1
    border.color: selected ? Theme.text : now ? Theme.accent : Theme.calendarBorder(entry.color)
    opacity: entry.done ? 0.6 : 1
    clip: true

    Accessible.role: Accessible.ListItem
    Accessible.name: entry.title
    Accessible.selected: selected

    Column {
        x: Theme.px(8)
        y: root.height < Theme.px(30) ? (root.height - title.height) / 2 : Theme.px(4)
        width: parent.width - 2 * x

        Label {
            id: title

            width: parent.width
            text: root.entry.title
            size: 13
            color: root.ink
            font.weight: Font.Medium
            font.strikeout: root.entry.done
            wrapMode: root.height > Theme.px(64) ? Text.WordWrap : Text.NoWrap
            maximumLineCount: Math.max(1, Math.floor(root.height / Theme.px(18)) - 1)
        }

        Label {
            visible: !root.entry.allDay && root.height >= Theme.px(40)
            width: parent.width
            text: Items.time(root.entry.start)
            size: 12
            color: root.ink
        }
    }

    HoverHandler {
        cursorShape: Qt.PointingHandCursor
    }

    TapHandler {
        gesturePolicy: TapHandler.ReleaseWithinBounds
        onTapped: Ui.selected = root.entry.key
        onDoubleTapped: Ui.edit(root.entry)
    }
}
