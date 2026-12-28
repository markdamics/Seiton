import QtQuick
import qs.services

/// One of a few: `options` are { text, value }.
Row {
    id: root

    property var options: []
    property var value

    signal chosen(var value)

    spacing: Theme.px(4)

    Repeater {
        model: root.options

        Btn {
            required property var modelData

            text: modelData.text
            flat: true
            on: modelData.value === root.value
            onClicked: root.chosen(modelData.value)
        }
    }
}
