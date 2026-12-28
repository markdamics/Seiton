import QtQuick
import qs.blocks
import qs.components
import qs.services
import "../common/items.js" as Items

Item {
    id: root

    readonly property bool wide: width >= Theme.px(700)
    readonly property int days: wide ? 7 : 3
    readonly property string first: wide ? Items.startOfWeek(Ui.day, Planner.settings.week_start) : Ui.day
    readonly property var columns: Array.from({ length: days }, (_, i) => Items.onDay(agenda.entries, Items.addDays(first, i)))
    readonly property bool showSide: Prefs.split && Ui.entry !== null && width >= Theme.px(1000)

    onDaysChanged: Ui.calendarDays = days
    Component.onCompleted: Ui.calendarDays = days

    Binding {
        target: Ui
        property: "columns"
        value: root.columns
    }

    AgendaData {
        id: agenda

        from: root.first
        days: root.days
    }

    WeekGrid {
        width: parent.width - (root.showSide ? side.width + Theme.gap : 0)
        height: parent.height
        first: root.first
        columns: root.columns
    }

    Scroll {
        id: side

        visible: root.showSide
        x: parent.width - width
        width: Theme.px(330)
        height: parent.height

        Loader {
            width: parent.width
            active: root.showSide
            sourceComponent: Details {}
        }
    }
}
