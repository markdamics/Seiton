import QtQuick
import QtQuick.Controls.Basic
import qs.services

/// Content that scrolls when it doesn't fit.
Flickable {
    id: root

    default property alias content: column.data
    property alias spacing: column.spacing

    contentWidth: width
    contentHeight: column.implicitHeight
    clip: true
    boundsBehavior: Flickable.StopAtBounds
    flickableDirection: Flickable.VerticalFlick

    /// Scrolls just enough to show `item`.
    function reveal(item) {
        const top = item.mapToItem(column, 0, 0).y, bottom = top + item.height, room = Theme.px(12);
        if (top < contentY)
            contentY = Math.max(0, top - room);
        else if (bottom > contentY + height)
            contentY = Math.min(contentHeight - height, bottom - height + room);
    }

    ScrollBar.vertical: ScrollBar {
        policy: root.contentHeight > root.height + 1 ? ScrollBar.AsNeeded : ScrollBar.AlwaysOff
        contentItem: Rectangle {
            implicitWidth: 4
            radius: 2
            color: Theme.alpha(Theme.faint, 0.6)
        }
    }

    Column {
        id: column

        width: root.width
        spacing: Theme.px(22)
    }
}
