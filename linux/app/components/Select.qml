import QtQuick
import QtQuick.Controls.Basic
import qs.services

/// A button that opens a list of choices: `options` are { text, value }.
Btn {
    id: root

    property var options: []
    property var value
    /// Shown for a value that isn't among the options.
    property string otherText

    signal chosen(var value)

    endIcon: "down"

    text: options.find(option => option.value === value)?.text ?? otherText
    onClicked: popup.opened ? popup.close() : popup.open()

    Popup {
        id: popup

        // Above the button if there is no room below it.
        readonly property real below: root.Window.height - root.mapToItem(null, 0, root.height).y

        y: below < height + 8 && opened ? -height - 4 : root.height + 4
        width: Math.max(root.width, list.contentWidth + 2 * padding)
        height: Math.min(list.contentHeight, Theme.px(300)) + 2 * padding
        padding: Theme.px(6)
        closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutsideParent
        focus: true

        onOpened: {
            list.currentIndex = root.options.findIndex(option => option.value === root.value);
            list.forceActiveFocus();
        }

        background: Rectangle {
            color: Theme.popup
            radius: Theme.radius
            border.width: 1
            border.color: Theme.accent
        }

        contentItem: ListView {
            id: list

            clip: true
            model: root.options
            contentWidth: Theme.px(150)
            boundsBehavior: Flickable.StopAtBounds
            keyNavigationEnabled: true

            function choose(index) {
                popup.close();
                if (index >= 0)
                    root.chosen(root.options[index].value);
            }

            Keys.onReturnPressed: choose(currentIndex)
            Keys.onEnterPressed: choose(currentIndex)

            delegate: Btn {
                required property var modelData
                required property int index

                width: list.width
                implicitHeight: Theme.px(36)
                flat: true
                on: list.currentIndex === index
                text: modelData.text
                onClicked: list.choose(index)

                Component.onCompleted: list.contentWidth = Math.max(list.contentWidth, implicitWidth)
            }
        }
    }
}
