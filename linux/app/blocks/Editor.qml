import QtQuick
import qs.components
import qs.services
import "../common/items.js" as Items

/// Changes a task or an event, or makes an event in the calendar. Lies over
/// the whole window.
Rectangle {
    id: root

    /// What Ui.editing was when this opened. The item can change in the
    /// meantime; seitond then keeps both changes.
    property var editing
    readonly property bool isTask: editing.type === "task"
    readonly property var before: editing.before
    readonly property bool series: !!before?.repeat && !isTask

    /// For a repeating event: "one" occurrence or "all".
    property string scope: series ? "one" : "all"
    property string parent_id
    property bool allDay: false
    /// In minutes, and null for the usual length of a task. For all-day events,
    /// `days`.
    property var minutes: null
    property int days: 1
    property string rule: ""
    property var reminder: null
    property string error: ""

    /// The reminder that was taken out when this became all day.
    property var timedReminder: null

    /// Null without a day and a time, and for the whole day.
    readonly property var start: !allDay && Items.isDay(day.text) && Items.isTime(time.text) ? Items.at(day.text, time.text) : null
    readonly property int length: minutes ?? Planner.settings.task_minutes
    /// The end isn't stored: it sets `minutes` or `days`, if it can be used.
    property bool endValid: true
    readonly property string startNote: {
        if (isTask && !day.text && !time.text && !allDay)
            return "Needs a time";
        if (!Items.isDay(day.text))
            return day.text ? "" : "Needs a day";
        return Items.relativeDay(day.text, Planner.today) + (allDay || time.text ? "" : ", needs a time");
    }

    readonly property bool valid: {
        if (!title.text.trim() || isTask && !due.valid || repeat.used && !repeat.valid)
            return false;
        if (isTask && !allDay && !day.text && !time.text)
            return true;
        return Items.isDay(day.text) && (allDay || start !== null) && endValid;
    }

    color: Theme.alpha(Theme.background, 0.7)

    Component.onCompleted: {
        const item = before;
        title.text = item?.title ?? "";
        notes.text = item?.notes ?? "";
        rule = item?.repeat?.rule ?? "";
        reminder = item ? item.reminders[0]?.minutes_before ?? null : Planner.settings.event_reminder_minutes;
        if (isTask) {
            parent_id = item.list_id;
            minutes = item.minutes;
            due.text = item.due ?? "";
            if (item.planned_at) {
                const start = Items.parse(item.planned_at);
                day.text = Items.dayOf(start);
                time.text = Items.time(start);
            } else if (item.planned_day) {
                allDay = true;
                day.text = item.planned_day;
            }
            showEnd();
        } else {
            parent_id = item?.calendar_id ?? Planner.usualParent("event") ?? "";
            place.text = item?.location ?? "";
            showTime();
        }
        title.focusInput();
        title.input.cursorPosition = title.text.length;
    }

    /// Fills in the time of this occurrence, or of the first one.
    function showTime() {
        if (!before) {
            [day.text, time.text] = editing.start.split("T");
            minutes = Planner.settings.event_minutes;
            showEnd();
            return;
        }
        const shown = scope === "one" ? editing.occurrence.time : before.time;
        allDay = shown.type === "all_day";
        const start = Items.interval(shown).start;
        day.text = Items.dayOf(start);
        time.text = allDay ? Planner.settings.day_start.slice(0, 5) : Items.time(start);
        minutes = allDay ? Planner.settings.event_minutes : shown.minutes;
        days = allDay ? shown.days : 1;
        showEnd();
    }

    /// Moves the end along with the start.
    function showEnd() {
        if (allDay) {
            if (!Items.isDay(day.text))
                return;
            endDay.text = Items.addDays(day.text, days - 1);
        } else {
            if (!start)
                return;
            const end = Items.later(start, length);
            endDay.text = Items.dayOf(end);
            endTime.text = Items.time(end);
        }
        endValid = true;
    }

    function readEnd() {
        if (allDay) {
            const count = Items.isDay(day.text) && Items.isDay(endDay.text) ? Items.daysBetween(day.text, endDay.text) + 1 : 0;
            endValid = count > 0;
            if (endValid)
                days = count;
            return;
        }
        const end = Items.isDay(endDay.text) && Items.isTime(endTime.text) ? Items.at(endDay.text, endTime.text) : null;
        endValid = start !== null && end !== null && end >= start;
        if (endValid)
            minutes = Items.minutesBetween(start, end);
    }

    function toggleAllDay() {
        allDay = !allDay;
        if (allDay) {
            if (!day.text)
                day.text = Planner.today;
            // It would come at midnight, or just before.
            if (reminder !== null && reminder < 1440) {
                timedReminder = reminder;
                reminder = null;
            }
        } else {
            if (!time.text)
                time.text = Planner.settings.day_start.slice(0, 5);
            reminder = reminder ?? timedReminder;
            timedReminder = null;
        }
        showEnd();
    }

    function reminders(old) {
        // An item can have more of them, which this form doesn't show.
        if (reminder === (old[0]?.minutes_before ?? null))
            return old;
        return reminder === null ? [] : [{ minutes_before: reminder }];
    }

    function save() {
        if (!valid)
            return;
        const after = before ? Items.copy(before) : {
            id: Items.newId(),
            reminders: [],
            repeat: null,
            replaces: null
        };
        after.title = title.text.trim();
        after.notes = notes.text;
        after.reminders = reminders(after.reminders);
        const done = () => Ui.editing = null, failed = message => error = message;
        const added = id => {
            Ui.selected = "event:" + id;
            done();
        };
        if (isTask) {
            after.list_id = parent_id;
            after.minutes = minutes;
            after.due = due.text || null;
            // Only if it was changed, because seconds aren't shown.
            const old = before.planned_at ? Items.parse(before.planned_at) : null;
            if (!start || !old || Items.dayOf(old) !== day.text || Items.time(old) !== Items.time(start))
                after.planned_at = start ? start.toISOString() : null;
            after.planned_day = allDay ? day.text : null;
            after.repeat = Items.withRule(after.repeat, rule);
            Seitond.call("update_task", { before, after }, done, failed);
            return;
        }
        after.calendar_id = parent_id;
        after.location = place.text.trim();
        after.time = eventTime(before ? scope === "one" && series ? editing.occurrence.time : before.time : null);
        if (series && scope === "one") {
            after.replaces = { series: before.id, original_start: Items.originalStart(editing.occurrence) };
            after.repeat = null;
            Seitond.call("save_event", after, added, failed);
            return;
        }
        after.repeat = Items.withRule(after.repeat, rule);
        if (before)
            Seitond.call("update_event", { before, after }, done, failed);
        else
            Seitond.call("save_event", after, added, failed);
    }

    function eventTime(old) {
        if (allDay)
            return { type: "all_day", start: day.text, days };
        if (old?.type === "timed") {
            const same = Items.parse(old.start).getTime() === start.getTime();
            return { type: "timed", start: same ? old.start : Planner.zoned(start, Items.zoneOf(old.start)), minutes };
        }
        return { type: "timed", start: Planner.zoned(start), minutes };
    }

    function lengths(value) {
        const known = [15, 30, 45, 60, 90, 120, 180, 240];
        if (value && !known.includes(value))
            known.push(value);
        return known.sort((a, b) => a - b).map(value => ({ text: Items.length(value), value }));
    }

    Keys.onEscapePressed: Ui.editing = null

    // Nothing behind this can be clicked.
    MouseArea {
        anchors.fill: parent
        hoverEnabled: true
        onClicked: root.forceActiveFocus()
        onWheel: wheel => wheel.accepted = true
    }

    Rectangle {
        anchors.centerIn: parent
        width: Math.min(parent.width - 2 * Theme.gap, Theme.px(640))
        height: Math.min(parent.height - 2 * Theme.gap, form.contentHeight + 2 * form.y + buttons.height + Theme.px(16))
        radius: Theme.radius
        color: Theme.popup
        border.width: 2
        border.color: Theme.accent

        MouseArea {
            anchors.fill: parent
        }

        Scroll {
            id: form

            x: Theme.px(20)
            y: Theme.px(20)
            width: parent.width - 2 * x
            height: buttons.y - y - Theme.px(16)
            spacing: 0

            Label {
                height: Theme.px(30)
                text: root.isTask ? "Edit task" : root.before ? "Edit event" : "New event"
                color: Theme.accent
            }

            Field {
                id: title

                width: parent.width
                size: 18
                implicitHeight: Theme.px(52)
                placeholder: "Title"
                invalid: root.before !== null && text.trim() === ""
                onAccepted: root.save()
            }

            Item {
                width: 1
                height: Theme.px(8)
            }

            FormRow {
                visible: root.series
                first: true
                label: "Change"

                Choice {
                    options: [{ text: "Only this one", value: "one" }, { text: "Every one", value: "all" }]
                    value: root.scope
                    onChosen: value => {
                        root.scope = value;
                        root.showTime();
                    }
                }
            }

            FormRow {
                first: !root.series
                label: "Starts"
                note: root.startNote

                DayField {
                    id: day

                    optional: root.isTask
                    onEdited: root.showEnd()
                    onAccepted: root.save()
                }

                TimeField {
                    id: time

                    visible: !root.allDay
                    optional: root.isTask
                    onEdited: root.showEnd()
                    onAccepted: root.save()
                }
            }

            FormRow {
                // A task is for one day at most.
                visible: root.allDay ? !root.isTask : root.start !== null
                label: "Ends"
                note: !root.endValid ? "Can't be before the start" : root.allDay ? (root.days === 1 ? "1 day" : root.days + " days") : Items.length(root.length)

                DayField {
                    id: endDay

                    invalid: !root.endValid
                    onEdited: root.readEnd()
                    onAccepted: root.save()
                }

                TimeField {
                    id: endTime

                    visible: !root.allDay
                    invalid: !root.endValid
                    onEdited: root.readEnd()
                    onAccepted: root.save()
                }
            }

            FormRow {
                label: "All day"

                Toggle {
                    on: root.allDay
                    label: "All day"
                    onToggled: root.toggleAllDay()
                }
            }

            FormRow {
                // Used to find a free time for it.
                visible: root.isTask && !root.allDay && root.start === null
                label: "Length"

                Select {
                    options: [{ text: "Usual, " + Items.length(Planner.settings.task_minutes), value: null }].concat(root.lengths(root.minutes))
                    value: root.minutes
                    onChosen: value => root.minutes = value
                }
            }

            FormRow {
                visible: root.isTask
                label: "Due"
                note: due.valid && due.text ? Items.relativeDay(due.text, Planner.today) : ""

                DayField {
                    id: due

                    optional: true
                    onAccepted: root.save()
                }
            }

            FormRow {
                label: root.isTask ? "List" : "Calendar"

                Select {
                    options: (root.isTask ? Planner.lists : Planner.calendars).map(p => ({ text: p.name, value: p.id }))
                    value: root.parent_id
                    onChosen: value => root.parent_id = value
                }
            }

            FormRow {
                visible: !root.isTask
                label: "Place"

                Field {
                    id: place

                    width: Theme.px(300)
                    placeholder: "Nowhere special"
                    onAccepted: root.save()
                }
            }

            FormRow {
                // One occurrence by itself doesn't repeat.
                visible: root.scope === "all" && !root.before?.replaces
                label: "Repeat"

                Select {
                    options: Items.REPEATS.map(r => ({ text: r.name, value: r.rule }))
                    value: Items.endlessRule(root.rule)
                    otherText: Items.repeatName(value)
                    onChosen: value => root.rule = Items.changeRule(root.rule, value)
                }
            }

            RepeatFields {
                id: repeat

                // Only if there is something to repeat.
                readonly property bool used: root.rule !== "" && root.scope === "all" && !root.before?.replaces

                visible: used
                width: parent.width
                bottomPadding: Theme.px(12)
                rule: root.rule
                day: day.text || due.text
                onChosen: rule => root.rule = rule
            }

            FormRow {
                label: "Remind me"

                Select {
                    options: [null, 0, 5, 10, 15, 30, 60, 1440].map(value => ({ text: Items.reminderName(value), value }))
                    value: root.reminder
                    otherText: Items.reminderName(root.reminder)
                    onChosen: value => root.reminder = value
                }
            }

            Field {
                id: notes

                width: parent.width
                multiline: true
                placeholder: "Notes"
                onAccepted: root.save()
            }
        }

        Item {
            id: buttons

            x: Theme.px(20)
            y: parent.height - height - Theme.px(20)
            width: parent.width - 2 * x
            height: Theme.control

            Label {
                width: parent.width - save.width - cancel.width - Theme.px(24)
                height: parent.height
                text: root.error
                size: 13
                color: Theme.error
                wrapMode: Text.Wrap
            }

            Btn {
                id: cancel

                anchors.right: save.left
                anchors.rightMargin: Theme.px(8)
                text: "Cancel"
                onClicked: Ui.editing = null
            }

            Btn {
                id: save

                anchors.right: parent.right
                text: "Save"
                primary: true
                enabled: root.valid
                onClicked: root.save()
            }
        }
    }
}
