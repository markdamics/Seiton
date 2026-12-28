import QtQuick
import qs.services
import "../common/items.js" as Items

/// A day such as 2026-12-28. Up and Down go to the next and previous one, and
/// the button opens a month to choose from.
Field {
    id: root

    property bool optional: false
    readonly property bool valid: Items.isDay(text) || optional && text === ""

    implicitWidth: Theme.px(156)
    rightSpace: Theme.px(38)
    placeholder: optional ? "No date" : "2026-12-28"
    invalid: !valid
    onStepped: count => {
        text = Items.isDay(text) ? Items.addDays(text, count) : Planner.today;
        edited();
    }

    Btn {
        anchors {
            right: parent.right
            rightMargin: Theme.px(3)
            verticalCenter: parent.verticalCenter
        }
        implicitWidth: Theme.px(34)
        implicitHeight: root.height - Theme.px(8)
        flat: true
        icon: "calendar"
        Accessible.name: "Choose a day"
        onClicked: popup.opened ? popup.close() : popup.openAt(Items.isDay(root.text) ? root.text : "")
    }

    DayPopup {
        id: popup

        onChosen: day => {
            root.text = day;
            root.edited();
        }
    }
}
