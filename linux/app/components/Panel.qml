import QtQuick
import qs.services

/// A group of things with a heading: above a box in the Sidebar layout, and
/// inside a tile in the Tiles layout.
Item {
    id: root

    property string title
    /// At the right of the heading.
    property string hint
    property int padding: 0
    /// The entries shown in here, to mark the tile with the selected one.
    property var entries: []
    readonly property bool tiles: Prefs.layout === "tiles"
    readonly property bool active: tiles && entries.some(e => e.key === Ui.selected)
    default property alias content: body.data

    implicitWidth: parent ? parent.width : 0
    implicitHeight: box.y + box.height

    Label {
        id: heading

        visible: text !== "" && !root.tiles
        text: root.title
        color: Theme.accent
        x: Theme.px(10)
        width: parent.width - 2 * x - hint.width
    }

    Label {
        id: hint

        visible: text !== "" && !root.tiles
        text: root.hint
        color: Theme.subtext
        size: 14
        anchors.right: parent.right
        anchors.rightMargin: Theme.px(10)
    }

    Rectangle {
        id: box

        y: heading.visible ? heading.height + Theme.px(8) : 0
        width: parent.width
        height: column.height + (root.tiles ? 2 * Theme.px(14) : 2)
        radius: Theme.radius
        color: Theme.panel
        border.width: root.tiles ? 2 : 1
        border.color: root.active ? Theme.accent : Theme.border

        Column {
            id: column

            readonly property int inset: root.tiles ? Theme.px(14) : 1

            x: inset
            y: inset
            width: parent.width - 2 * inset

            Item {
                visible: root.tiles && root.title !== ""
                width: parent.width
                height: Theme.px(30)

                Label {
                    x: Theme.px(6)
                    text: root.title
                    color: Theme.accent
                    width: parent.width - 2 * x
                }

                Label {
                    anchors.right: parent.right
                    anchors.rightMargin: Theme.px(6)
                    text: root.hint
                    color: Theme.subtext
                    size: 14
                }
            }

            Column {
                id: body

                x: root.padding
                width: parent.width - 2 * root.padding
                topPadding: root.tiles ? 0 : root.padding * 0.6
                bottomPadding: root.tiles ? 0 : root.padding * 0.6
            }
        }
    }
}
