import QtQuick
import qs.components
import qs.services
import "../common/items.js" as Items

/// A task or an event in a list.
Rectangle {
    id: root

    required property var entry
    property bool first: false
    /// "time" shows the time from start to end at the left, "check" a checkbox
    /// there and the start at the right.
    property string lead: "check"
    /// Fills the row, for what is going on now.
    property bool highlight: false
    readonly property bool selected: Ui.selected === entry.key
    readonly property bool isTask: entry.type === "task"
    readonly property color ink: highlight ? Theme.accentText : Theme.text
    readonly property color tint: highlight ? Theme.accentText : Theme.calendarText(entry.color)

    width: parent ? parent.width : 0
    height: Theme.row
    radius: highlight || Prefs.layout === "tiles" ? Theme.innerRadius : 0
    color: highlight ? Theme.accent : selected ? Theme.selected : hover.hovered ? Theme.alpha(Theme.selected, 0.4) : "transparent"
    border.width: highlight && selected ? 2 : 0
    border.color: Theme.text

    Accessible.role: Accessible.ListItem
    Accessible.name: entry.title + ", " + entry.note
    Accessible.selected: selected

    onSelectedChanged: revealWhenSelected()
    Component.onCompleted: revealWhenSelected()

    function revealWhenSelected() {
        if (!selected)
            return;
        // Once the rows around it have their places too.
        Qt.callLater(() => {
            for (let item = root?.parent; item; item = item.parent) {
                if (item.reveal && item.main !== undefined) {
                    item.reveal(root);
                    return;
                }
            }
        });
    }

    Line {
        visible: !root.first && !root.highlight
    }

    HoverHandler {
        id: hover
    }

    TapHandler {
        onTapped: Ui.selected = root.entry.key
        onDoubleTapped: Ui.edit(root.entry)
    }

    Item {
        id: leading

        x: Theme.px(root.lead === "time" ? 18 : 0)
        width: Theme.px(root.lead === "time" ? 118 : 54)
        height: parent.height

        Label {
            visible: root.lead === "time"
            anchors.verticalCenter: parent.verticalCenter
            text: !visible ? "" : root.entry.allDay ? "All day" : Items.time(root.entry.start) + "-" + Items.time(root.entry.end)
            color: root.highlight ? Theme.accentText : root.entry.done ? Theme.faint : Theme.accent
        }

        Rectangle {
            visible: root.lead === "check" && !root.isTask
            anchors.centerIn: parent
            width: Theme.px(10)
            height: width
            radius: 3
            color: root.tint
        }
    }

    Column {
        anchors {
            left: leading.right
            right: trailing.left
            rightMargin: Theme.px(12)
            verticalCenter: parent.verticalCenter
        }
        spacing: 1

        Label {
            width: parent.width
            text: root.entry.title
            color: root.ink
            font.strikeout: root.entry.done
            font.weight: Prefs.layout === "tiles" ? Font.Medium : Font.Normal
        }

        Label {
            width: parent.width
            visible: text !== ""
            text: root.entry.note
            size: 13
            color: root.highlight ? Theme.accentText : Theme.subtext
        }
    }

    Label {
        id: trailing

        readonly property bool planned: root.lead === "check" && root.entry.start !== null

        anchors {
            right: parent.right
            rightMargin: root.lead === "time" && root.isTask ? Theme.px(54) : Theme.px(18)
            verticalCenter: parent.verticalCenter
        }
        width: Math.min(implicitWidth, root.width * 0.3)
        text: root.lead === "time" ? (root.isTask ? "" : root.entry.label) : planned ? Items.entryStart(root.entry, Planner.today) : ""
        size: root.lead === "time" ? 14 : 15
        color: root.lead === "time" ? root.tint : Theme.accent
    }

    // A larger target than the box itself.
    Item {
        visible: root.isTask
        x: root.lead === "time" ? parent.width - width : 0
        width: Theme.px(54)
        height: parent.height

        Accessible.role: Accessible.CheckBox
        Accessible.name: "Mark " + root.entry.title + " done"
        Accessible.checked: root.entry.done
        Accessible.onToggleAction: Planner.toggleDone(root.entry)

        Check {
            anchors.centerIn: parent
            on: root.entry.done
            tint: root.highlight ? Theme.accentText : Theme.accent
            tick: root.highlight ? Theme.accent : Theme.accentText
        }

        HoverHandler {
            cursorShape: Qt.PointingHandCursor
        }

        TapHandler {
            // Not also a tap on the row.
            gesturePolicy: TapHandler.WithinBounds
            onTapped: Planner.toggleDone(root.entry)
        }
    }
}
