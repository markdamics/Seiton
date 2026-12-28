import QtQuick
import qs.services

Rectangle {
    id: root

    property alias text: label.text

    implicitWidth: label.implicitWidth + Theme.px(14)
    implicitHeight: label.implicitHeight + Theme.px(4)
    radius: Math.min(Theme.innerRadius, 5)
    color: "transparent"
    border.width: 1
    border.color: Theme.border

    Label {
        id: label

        anchors.centerIn: parent
        size: 13
        color: Theme.subtext
    }
}
