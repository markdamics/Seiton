import QtQuick
import qs.components
import qs.services
import "../common/items.js" as Items

/// Some days beside each other, with the hours from top to bottom.
Rectangle {
    id: root

    required property string first
    /// The entries of each day.
    required property var columns
    readonly property int days: columns.length

    readonly property int gutter: Theme.px(56)
    readonly property real dayWidth: (width - gutter - Theme.px(22)) / days
    readonly property int mostAllDay: Math.max(0, ...columns.map(column => column.filter(e => e.allDay).length))

    // The planning hours, and more if something is outside of them.
    readonly property var timed: Items.flatMap(columns, (column, i) => column.filter(e => !e.allDay).map(e => span(e, i)))
    readonly property int startHour: Math.floor(Math.min(hourOf(Planner.settings.day_start), ...timed.map(s => s.from)))
    readonly property int endHour: {
        const start = hourOf(Planner.settings.day_start), end = hourOf(Planner.settings.day_end);
        return Math.ceil(Math.max(end > start ? end : 24, ...timed.map(s => s.to)));
    }
    readonly property real hourHeight: Math.max(Theme.px(Prefs.compact ? 40 : 52), (scroll.height - Theme.px(16)) / (endHour - startHour))

    radius: Theme.radius
    color: Theme.panel
    border.width: 1
    border.color: Theme.border

    function hourOf(time) {
        const [hours, minutes] = time.split(":").map(Number);
        return hours + minutes / 60;
    }

    /// The part of an entry that is on day `i`, in hours.
    function span(entry, i) {
        const day = Items.addDays(first, i);
        const hours = date => date.getHours() + date.getMinutes() / 60;
        return {
            from: entry.start < Items.at(day) ? 0 : hours(entry.start),
            to: entry.end >= Items.at(Items.addDays(day, 1)) ? 24 : hours(entry.end)
        };
    }

    Item {
        id: header

        x: Theme.px(14)
        y: Theme.px(14)
        width: parent.width - 2 * x
        height: Theme.px(36) + root.mostAllDay * Theme.px(30) + Theme.px(8)

        Repeater {
            model: root.days

            Item {
                id: head

                required property int index
                readonly property string day: Items.addDays(root.first, index)
                readonly property bool isToday: day === Planner.today

                x: root.gutter + index * root.dayWidth
                width: root.dayWidth - Theme.px(6)

                Rectangle {
                    width: parent.width
                    height: Theme.px(34)
                    radius: Theme.innerRadius
                    color: head.isToday ? Theme.accent : "transparent"

                    Label {
                        anchors.centerIn: parent
                        text: Items.shortDay(head.day)
                        color: head.isToday ? Theme.accentText : Theme.subtext
                        font.weight: head.isToday ? Font.DemiBold : Font.Normal
                    }

                    HoverHandler {
                        cursorShape: Qt.PointingHandCursor
                    }

                    TapHandler {
                        onTapped: {
                            Ui.showDay(head.day);
                            Ui.go("agenda");
                        }
                    }
                }

                Repeater {
                    model: (root.columns[head.index] ?? []).filter(e => e.allDay)

                    GridEntry {
                        required property var modelData
                        required property int index

                        entry: modelData
                        y: Theme.px(38) + index * Theme.px(30)
                        width: parent.width
                        height: Theme.px(26)
                    }
                }
            }
        }
    }

    Scroll {
        id: scroll

        x: Theme.px(14)
        anchors {
            top: header.bottom
            bottom: parent.bottom
            bottomMargin: Theme.px(8)
        }
        width: parent.width - 2 * x

        Item {
            width: parent.width
            height: (root.endHour - root.startHour) * root.hourHeight + Theme.px(12)

            Repeater {
                model: root.endHour - root.startHour + 1

                Item {
                    id: hour

                    required property int index

                    y: Theme.px(8) + index * root.hourHeight
                    width: parent.width

                    Label {
                        y: -height / 2
                        text: Items.pad((root.startHour + hour.index) % 24) + ":00"
                        size: 13
                        color: Theme.faint
                    }

                    Rectangle {
                        x: root.gutter
                        width: parent.width - x
                        height: 1
                        color: Theme.line
                    }
                }
            }

            Repeater {
                model: root.columns

                Item {
                    id: column

                    required property var modelData
                    required property int index
                    readonly property string day: Items.addDays(root.first, index)

                    x: root.gutter + index * root.dayWidth
                    y: Theme.px(8)
                    width: root.dayWidth - Theme.px(6)
                    height: (root.endHour - root.startHour) * root.hourHeight

                    // On an empty place, a new event at that time.
                    TapHandler {
                        onTapped: Ui.selected = ""
                        onDoubleTapped: point => {
                            const minutes = Math.floor((root.startHour + point.position.y / root.hourHeight) * 2) * 30;
                            Ui.editing = {
                                type: "event",
                                before: null,
                                start: column.day + "T" + Items.pad(Math.floor(minutes / 60) % 24) + ":" + Items.pad(minutes % 60)
                            };
                        }
                    }

                    Repeater {
                        model: Items.lanes(column.modelData.filter(e => !e.allDay))

                        GridEntry {
                            required property var modelData
                            readonly property var span: root.span(modelData.entry, column.index)

                            entry: modelData.entry
                            x: modelData.lane * column.width / modelData.lanes
                            y: (span.from - root.startHour) * root.hourHeight + 1
                            width: column.width / modelData.lanes - (modelData.lane < modelData.lanes - 1 ? 3 : 0)
                            height: Math.max(Theme.px(20), (span.to - span.from) * root.hourHeight - 3)
                        }
                    }
                }
            }

            Rectangle {
                id: nowLine

                readonly property int day: Items.daysBetween(root.first, Planner.today)
                readonly property real hours: Planner.now.getHours() + Planner.now.getMinutes() / 60

                visible: day >= 0 && day < root.days && hours >= root.startHour && hours <= root.endHour
                x: root.gutter + day * root.dayWidth
                y: Theme.px(8) + (hours - root.startHour) * root.hourHeight
                width: root.dayWidth - Theme.px(6)
                height: 2
                color: Theme.accent

                Rectangle {
                    x: -parent.x
                    anchors.verticalCenter: parent.verticalCenter
                    width: clock.implicitWidth + Theme.px(10)
                    height: Theme.px(22)
                    radius: Math.min(4, Theme.radius)
                    color: Theme.accent

                    Label {
                        id: clock

                        anchors.centerIn: parent
                        text: Items.time(Planner.now)
                        size: 13
                        font.weight: Font.DemiBold
                        color: Theme.accentText
                    }
                }
            }
        }
    }
}
