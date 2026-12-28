import QtQuick
import qs.services

/// A name at the left and controls at the right.
Item {
    id: root

    property string label
    property string note
    property bool first: false
    default property alias content: controls.data

    width: parent ? parent.width : 0
    implicitHeight: Math.max(Theme.px(Prefs.compact ? 48 : 58), controls.height + Theme.px(14), words.height + Theme.px(14))

    Line {
        visible: !root.first
    }

    Column {
        id: words

        anchors.verticalCenter: parent.verticalCenter
        width: root.width - controls.width - Theme.px(16)

        Label {
            width: parent.width
            text: root.label
        }

        Label {
            visible: text !== ""
            width: parent.width
            text: root.note
            size: 13
            color: Theme.subtext
            wrapMode: Text.Wrap
        }
    }

    Row {
        id: controls

        anchors {
            right: parent.right
            verticalCenter: parent.verticalCenter
        }
        spacing: Theme.px(8)
    }
}
