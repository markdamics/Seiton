import QtQuick
import qs.services
import "../common/items.js" as Items

/// A time such as 14:30. Up and Down change it by a quarter of an hour.
Field {
    property bool optional: false
    readonly property bool valid: Items.isTime(text) || optional && text === ""

    implicitWidth: Theme.px(86)
    placeholder: optional ? "--:--" : "09:00"
    invalid: !valid
    onStepped: count => {
        text = Items.isTime(text) ? Items.addMinutes(text, 15 * count) : Planner.settings.day_start.slice(0, 5);
        edited();
    }
}
