pragma Singleton

import QtQuick
import Quickshell
import Quickshell.Io
import "../common/items.js" as Items

/// What seitond has stored, kept up to date, and what can be done with it.
Singleton {
    id: root

    /// Changes every minute.
    readonly property date now: clock.date
    readonly property string today: Items.dayOf(now)
    /// The name of the computer's time zone, which JavaScript doesn't know.
    property string zone: Quickshell.env("TZ") || "UTC"

    property var calendars: []
    property var lists: []
    property var settings: ({
            day_start: "08:00:00",
            day_end: "20:00:00",
            task_minutes: 30,
            event_minutes: 60,
            event_reminder_minutes: 10,
            remind_at_task_start: true,
            week_start: "monday"
        })
    property var openTasks: []
    property var doneToday: []
    readonly property var looseTasks: openTasks.filter(task => !task.planned_at && !task.planned_day).map(entryOf)

    /// Today, for what is shown everywhere.
    property var todayAgenda: ({ occurrences: [], tasks: [] })
    readonly property var todayEntries: Items.onDay(Items.entries(todayAgenda, calendars, settings, today, true), today)
    readonly property var current: Items.current(todayEntries, now)
    readonly property int leftToday: todayEntries.filter(e => !e.done && (e.allDay || e.end > now)).length

    /// Goes up when tasks or events may be different, so ask for them again.
    property int revision: 0

    SystemClock {
        id: clock

        precision: SystemClock.Minutes
    }

    Process {
        running: !Quickshell.env("TZ")
        command: ["readlink", "-f", "/etc/localtime"]
        stdout: StdioCollector {
            onStreamFinished: {
                const found = /zoneinfo\/(.+)/.exec(text.trim());
                if (found)
                    root.zone = found[1];
            }
        }
    }

    Connections {
        target: Seitond
        function onChanged(names) {
            root.refresh(names);
        }
    }

    onTodayChanged: refresh(["tasks", "events"])
    // The connection may have been there first.
    Component.onCompleted: refresh(["tasks", "events", "lists", "calendars", "settings"])

    function refresh(names) {
        if (!Seitond.ready)
            return;
        if (names.includes("calendars"))
            Seitond.call("calendars", null, result => calendars = result);
        if (names.includes("lists"))
            Seitond.call("lists", null, result => lists = result);
        if (names.includes("settings"))
            Seitond.call("settings", null, result => settings = result);
        if (names.includes("tasks")) {
            Seitond.call("open_tasks", null, result => openTasks = result);
            Seitond.call("done_tasks", { since: Items.at(today).toISOString() }, result => doneToday = result);
        }
        if (names.includes("tasks") || names.includes("events") || names.includes("settings")) {
            Seitond.call("agenda", { from: today, days: 1 }, result => todayAgenda = result);
            revision++;
        }
    }

    function entryOf(task) {
        return Items.taskEntry(task, settings, today);
    }

    // Actions. The views change by themselves, because seitond announces every
    // change, including our own.

    /// Applies `change` to a copy of the item and sends the difference.
    function update(type, before, change) {
        const after = Items.copy(before);
        change(after);
        Seitond.call("update_" + type, { before, after });
    }

    function toggleDone(entry) {
        if (entry?.type !== "task")
            return;
        if (entry.done) {
            Seitond.call("reopen_task", { id: entry.task.id });
            return;
        }
        Seitond.call("complete_task", { id: entry.task.id }, next => {
            const when = next?.planned_at ? Items.dayOf(Items.parse(next.planned_at)) : next?.planned_day ?? next?.due;
            if (when)
                Ui.say("Next one: " + Items.relativeDay(when, today));
        });
    }

    function toggleStep(task, id) {
        update("task", task, after => {
            const step = after.steps.find(step => step.id === id);
            step.done = !step.done;
        });
    }

    function addStep(task, title) {
        update("task", task, after => after.steps.push({ id: Items.newId(), title, done: false }));
    }

    function plan(entry) {
        if (entry?.type !== "task" || entry.done)
            return;
        Seitond.call("plan_task", { id: entry.task.id }, start => {
            Ui.say(start ? "Planned for " + when(start) : "There is no free time in the next 30 days");
        });
    }

    /// How the API writes a time that belongs to a time zone.
    function zoned(date, zone) {
        return date.toISOString() + "[" + (zone || root.zone) + "]";
    }

    /// Where a new "task" or "event" goes unless the user says otherwise.
    function usualParent(type) {
        const all = type === "task" ? lists : calendars, last = type === "task" ? Prefs.list : Prefs.calendar;
        return (all.find(parent => parent.id === last) ?? all[0])?.id ?? null;
    }

    function planAt(task, start) {
        update("task", task, after => after.planned_at = start);
    }

    function when(start) {
        const date = Items.parse(start), day = Items.relativeDay(Items.dayOf(date), today);
        return (/^To/.test(day) ? day.toLowerCase() : day) + " at " + Items.time(date);
    }

    /// `all` is for repeating events: every occurrence instead of this one.
    function remove(entry, all) {
        const { type, title } = entry;
        if (type === "task") {
            Seitond.call("delete_task", { id: entry.task.id }, () => undoable(title, "save_task", entry.task));
            return;
        }
        const { event } = entry.occurrence, id = event.replaces ? event.replaces.series : event.id;
        const repeats = event.repeat || event.replaces;
        if (repeats && !all)
            Seitond.call("cancel_occurrence", entry.occurrence, () => Ui.say("Deleted one " + title));
        else if (repeats)
            Seitond.call("delete_event", { id }, () => Ui.say("Deleted every " + title));
        else
            Seitond.call("delete_event", { id }, () => undoable(title, "save_event", event));
    }

    function undoable(title, method, item) {
        Ui.say("Deleted " + title, "Undo", () => Seitond.call(method, item));
    }
}
