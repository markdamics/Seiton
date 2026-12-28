import QtQuick
import qs.services

/// A button. `primary` is filled, `on` marks the chosen one of several, and
/// `flat` leaves out the border.
Rectangle {
    id: root

    property string text
    property string icon
    /// After the text.
    property string endIcon
    property bool primary: false
    property bool on: false
    property bool flat: false
    property bool danger: false
    property real textSize: 15
    readonly property bool filled: primary || on
    readonly property color ink: filled ? Theme.accentText : danger ? Theme.error : Theme.text

    signal clicked

    implicitWidth: content.implicitWidth + Theme.px(text ? 32 : 22)
    implicitHeight: Theme.control
    radius: Theme.innerRadius
    color: filled ? Theme.accent : hover.hovered ? Theme.alpha(Theme.selected, 0.6) : "transparent"
    border.width: flat || filled ? 0 : 1
    border.color: Theme.border
    opacity: enabled ? 1 : 0.45

    Accessible.role: Accessible.Button
    Accessible.name: text
    Accessible.onPressAction: clicked()

    Row {
        id: content

        anchors.centerIn: parent
        spacing: Theme.px(10)

        Icon {
            visible: root.icon !== ""
            name: root.icon
            color: root.ink
            anchors.verticalCenter: parent.verticalCenter
        }

        Label {
            visible: root.text !== ""
            text: root.text
            color: root.ink
            size: root.textSize
            font.weight: root.primary ? Font.Medium : Font.Normal
            width: Math.min(implicitWidth, Math.max(0, root.width - Theme.px((root.icon ? 50 : 16) + (root.endIcon ? 26 : 0))))
            anchors.verticalCenter: parent.verticalCenter
        }

        Icon {
            visible: root.endIcon !== ""
            name: root.endIcon
            size: Theme.px(16)
            color: root.filled ? root.ink : Theme.subtext
            anchors.verticalCenter: parent.verticalCenter
        }
    }

    HoverHandler {
        id: hover

        cursorShape: Qt.PointingHandCursor
    }

    TapHandler {
        onTapped: root.clicked()
    }
}
