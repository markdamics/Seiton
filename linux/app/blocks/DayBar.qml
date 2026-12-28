import QtQuick
import qs.components
import qs.services
import "../common/items.js" as Items

/// The planning hours of a day from left to right, with what is already
/// planned and the place of something new.
Item {
    id: root

    property string day
    property var start: null
    property int minutes: 0

    readonly property var opens: Items.at(day, Planner.settings.day_start)
    readonly property var closes: {
        const end = Items.at(day, Planner.settings.day_end);
        return end > opens ? end : Items.at(Items.addDays(day, 1));
    }

    readonly property real hours: (closes - opens) / (60 * Items.MINUTE)
    readonly property int step: Math.max(1, Math.ceil(hours / 7))

    implicitHeight: Theme.px(68)

    function place(date) {
        return Math.max(0, Math.min(1, (date - opens) / (closes - opens))) * width;
    }

    AgendaData {
        id: agenda

        from: root.day
        days: 1
        showTasks: true
    }

    Rectangle {
        width: parent.width
        height: Theme.px(44)
        radius: Theme.innerRadius
        color: Theme.track
        clip: true

        Repeater {
            model: agenda.entries.filter(e => !e.allDay && !e.done)

            Rectangle {
                id: busy

                required property var modelData

                x: root.place(modelData.start)
                width: Math.max(0, root.place(modelData.end) - x - 2)
                height: parent.height
                radius: Theme.innerRadius
                color: Theme.calendarFill(modelData.color)
                border.width: 1
                border.color: Theme.calendarBorder(modelData.color)

                Label {
                    x: Theme.px(8)
                    width: parent.width - 2 * x
                    height: parent.height
                    text: busy.modelData.title
                    size: 12
                    color: Theme.calendarText(busy.modelData.color)
                }
            }
        }

        Rectangle {
            visible: root.start !== null
            x: root.start ? root.place(root.start) : 0
            width: root.start ? Math.max(6, root.place(new Date(root.start.getTime() + root.minutes * Items.MINUTE)) - x) : 0
            height: parent.height
            radius: Theme.innerRadius
            color: Theme.accent
        }
    }

    Repeater {
        // At whole hours, and no more than fit.
        model: Math.floor(root.hours / root.step) + 1

        Label {
            required property int index
            readonly property var hour: new Date(root.opens.getTime() + index * root.step * 60 * Items.MINUTE)

            x: Math.max(0, Math.min(root.width - width, root.place(hour) - width / 2))
            y: Theme.px(48)
            text: Items.time(hour)
            size: 12
            color: Theme.faint
        }
    }
}
