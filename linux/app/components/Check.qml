import QtQuick
import qs.services

Rectangle {
    id: root

    property bool on: false
    property color tint: Theme.accent
    property color tick: Theme.accentText

    implicitWidth: Theme.px(20)
    implicitHeight: implicitWidth
    radius: Math.min(Theme.innerRadius, 6)
    color: on ? tint : "transparent"
    border.width: 1
    border.color: tint

    Icon {
        anchors.centerIn: parent
        visible: root.on
        name: "check"
        size: Theme.px(13)
        stroke: 3
        color: root.tick
    }
}
