import QtQuick
import qs.services

/// Shows a value, and asks for the other one with `toggled`.
Rectangle {
    id: root

    property bool on: false
    property string label

    signal toggled

    implicitWidth: Theme.px(44)
    implicitHeight: Theme.px(26)
    radius: Theme.innerRadius
    color: on ? Theme.accent : "transparent"
    border.width: 1
    border.color: Theme.accent

    Accessible.role: Accessible.CheckBox
    Accessible.name: label
    Accessible.checked: on
    Accessible.onToggleAction: toggled()

    Rectangle {
        x: root.on ? root.width - width - Theme.px(4) : Theme.px(4)
        anchors.verticalCenter: parent.verticalCenter
        width: Theme.px(18)
        height: width
        radius: Math.max(0, Theme.innerRadius - 1)
        color: root.on ? Theme.accentText : Theme.faint

        Behavior on x {
            NumberAnimation {
                duration: 120
            }
        }

        Icon {
            anchors.centerIn: parent
            visible: root.on
            name: "check"
            size: Theme.px(12)
            stroke: 3
            color: Theme.accent
        }
    }

    HoverHandler {
        cursorShape: Qt.PointingHandCursor
    }

    TapHandler {
        onTapped: root.toggled()
    }
}
