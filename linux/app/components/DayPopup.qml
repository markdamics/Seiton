import QtQuick
import QtQuick.Controls.Basic
import qs.services

/// A month to choose a day from, below the item it is in, or above it if there
/// is no room.
Popup {
    id: root

    signal chosen(string day)

    readonly property real below: parent ? parent.Window.height - parent.mapToItem(null, 0, parent.height).y : 0

    function openAt(day) {
        picker.show(day);
        open();
    }

    y: opened && below < height + 8 ? -height - 4 : (parent?.height ?? 0) + 4
    // Moves it into the window at the sides.
    margins: Theme.px(4)
    padding: Theme.px(10)
    closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutsideParent
    focus: true
    onOpened: picker.forceActiveFocus()

    background: Rectangle {
        color: Theme.popup
        radius: Theme.radius
        border.width: 1
        border.color: Theme.accent
    }

    contentItem: MonthPicker {
        id: picker

        focus: true
        onChosen: day => {
            root.close();
            root.chosen(day);
        }
    }
}
