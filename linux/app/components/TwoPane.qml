import QtQuick
import qs.services

/// Two columns that scroll on their own, or one below the other in a narrow
/// window.
Item {
    id: root

    property Component main
    property Component side
    /// How much wider the main column is.
    property real ratio: 1.7
    property bool showSide: true
    readonly property bool wide: width >= Theme.px(760)
    readonly property int sideWidth: showSide && wide ? Math.round((width - gap) / (1 + ratio)) : 0
    readonly property int gap: Prefs.layout === "tiles" ? Theme.gap : Theme.px(20)

    /// Keeps the selected row in view.
    function reveal(item) {
        for (const scroll of [left, right]) {
            for (let parent = item.parent; parent; parent = parent.parent) {
                if (parent === scroll.contentItem) {
                    scroll.reveal(item);
                    return;
                }
            }
        }
    }

    Scroll {
        id: left

        width: parent.width - (root.sideWidth ? root.sideWidth + root.gap : 0)
        height: parent.height
        spacing: root.gap

        Loader {
            width: parent.width
            sourceComponent: root.main
        }

        Loader {
            width: parent.width
            active: root.showSide && !root.wide
            visible: active
            sourceComponent: root.side
        }
    }

    Scroll {
        id: right

        visible: root.sideWidth > 0
        x: parent.width - width
        width: root.sideWidth
        height: parent.height

        Loader {
            width: parent.width
            active: root.showSide && root.wide
            sourceComponent: root.side
        }
    }
}
