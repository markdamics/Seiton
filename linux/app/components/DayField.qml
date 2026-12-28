import QtQuick
import qs.services
import "../common/items.js" as Items

/// A day such as 2026-12-28. Up and Down go to the next and previous one.
Field {
    id: root

    property bool optional: false
    readonly property bool valid: Items.isDay(text) || optional && text === ""

    implicitWidth: Theme.px(140)
    placeholder: optional ? "No date" : "2026-12-28"
    invalid: !valid
    onStepped: count => {
        text = Items.isDay(text) ? Items.addDays(text, count) : Planner.today;
        edited();
    }
}
