import QtQuick
import qs.services

/// How far along something is, from 0 to 1.
Item {
    id: root

    property real value: 0
    property int thickness: Theme.px(14)
    readonly property real place: Math.max(0, Math.min(1, value)) * (width - handle.width - 12)

    implicitHeight: thickness + Theme.px(12)

    Rectangle {
        width: root.place
        height: root.thickness
        radius: Math.min(4, Theme.radius)
        color: Theme.accent
        anchors.verticalCenter: parent.verticalCenter
    }

    Rectangle {
        id: handle

        x: root.place + 6
        width: 4
        height: root.height
        radius: 2
        color: Theme.accent
    }

    Rectangle {
        x: handle.x + handle.width + 6
        width: Math.max(0, root.width - x)
        height: root.thickness
        radius: Math.min(4, Theme.radius)
        color: Theme.track
        anchors.verticalCenter: parent.verticalCenter
    }
}
