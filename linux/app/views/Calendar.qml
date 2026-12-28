import QtQuick
import qs.blocks
import qs.components
import qs.services
import "../common/items.js" as Items

Item {
    id: root

    readonly property bool wide: width >= Theme.px(700)
    readonly property var monthDays: Items.monthDays(Ui.day, Planner.settings.week_start)
    readonly property int days: Prefs.month ? monthDays.length : wide ? 7 : 3
    readonly property string first: Prefs.month ? monthDays[0] : wide ? Items.startOfWeek(Ui.day, Planner.settings.week_start) : Ui.day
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

    Loader {
        width: parent.width - (root.showSide ? side.width + Theme.gap : 0)
        height: parent.height
        sourceComponent: Prefs.month ? month : week
    }

    Component {
        id: week

        WeekGrid {
            first: root.first
            columns: root.columns
        }
    }

    Component {
        id: month

        MonthGrid {
            month: Ui.day
            first: root.first
            columns: root.columns
        }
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
