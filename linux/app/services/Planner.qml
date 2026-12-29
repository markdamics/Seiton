pragma Singleton

import QtQuick
import Quickshell
import Quickshell.Io
import "../common/items.js" as Items

/// What seitond has stored, kept up to date, and what can be done with it.
Singleton {
    id: root

    /// In demo mode, the time that stands still. See linux/demo.
    readonly property string demo: Quickshell.env("SEITON_DEMO") || ""
    /// Changes every minute.
    readonly property date now: demo ? Items.at(demo.slice(0, 10), demo.slice(11, 16)) : clock.date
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

    /// Planned for an earlier day, but not done.
    readonly property var unfinished: Items.unfinished(openTasks, settings, today)
    /// By id, what repeating tasks were before they were done, and the next
    /// ones that were made then. For undoing it as long as the app runs.
    property var repeated: ({})

    /// Today, for what is shown everywhere.
    property var todayAgenda: ({ occurrences: [], tasks: [] })
    readonly property var todayEntries: Items.onDay(Items.entries(todayAgenda, calendars, settings, today, true), today)
    readonly property var current: Items.current(todayEntries, now)
    readonly property int leftToday: todayEntries.filter(e => !e.done && (e.allDay || e.end > now)).length + unfinished.length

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
        const before = entry.task;
        if (entry.done) {
            if (repeated[before.id])
                undoComplete(before.id);
            else
                Seitond.call("reopen_task", { id: before.id });
            return;
        }
        Seitond.call("complete_task", { id: before.id }, next => {
            if (!next)
                return;
            repeated[before.id] = { before, next };
            const when = next.planned_at ? Items.dayOf(Items.parse(next.planned_at)) : next.planned_day ?? next.due;
            Ui.say("Next one: " + Items.relativeDay(when, today), "Undo", () => undoComplete(before.id));
        });
    }

    /// For a repeating task, which also takes back the next one.
    function undoComplete(id) {
        const done = repeated[id];
        // Undone in another way in the meantime.
        if (!done)
            return;
        delete repeated[id];
        Seitond.call("undo_complete", done, undone => {
            if (!undone)
                Ui.say("The next one was changed, so it stays");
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

    /// Changes when tasks are planned, one after the other, with one undo for
    /// all. `change(task, done, failed)` gives the task as it is afterwards, or
    /// null if nothing changed. `message(moved)` says what happened.
    function reschedule(entries, change, message) {
        const tasks = entries.filter(e => e?.type === "task" && !e.done).map(e => e.task);
        const moved = [];
        let problem = "";
        const undo = i => {
            // Only the time, in case something else was changed since.
            if (i < moved.length)
                Seitond.call("update_task", moved[i], () => undo(i + 1), error => {
                    Ui.say(error);
                    undo(i + 1);
                });
        };
        const next = i => {
            if (i < tasks.length) {
                change(tasks[i], after => {
                    if (after)
                        moved.push({ before: after, after: tasks[i] });
                    next(i + 1);
                }, error => {
                    problem = error;
                    next(i + 1);
                });
            } else if (moved.length) {
                Ui.say(message(moved) + (problem ? ". " + problem : ""), "Undo", () => undo(0));
            } else if (tasks.length) {
                Ui.say(problem || message(moved));
            }
        };
        next(0);
    }

    function titles(moved) {
        return moved.length === 1 ? moved[0].after.title : moved.length + " tasks";
    }

    /// `planned` is what changes, such as { planned_at, planned_day }.
    function replan(task, planned, done, failed) {
        const after = Object.assign(Items.copy(task), planned);
        Seitond.call("update_task", { before: task, after }, () => done(after), failed);
    }

    /// Plans tasks at the first free time, in the order they are given.
    function plan(entries) {
        let already = null, full = 0;
        reschedule(entries, (task, done, failed) => {
            Seitond.call("plan_task", { id: task.id }, start => {
                if (!start)
                    full++;
                else if (task.planned_at && Items.parse(task.planned_at).getTime() === Items.parse(start).getTime())
                    already = start;
                else
                    return done(Object.assign(Items.copy(task), { planned_at: start, planned_day: null }));
                done(null);
            }, failed);
        }, moved => {
            if (!moved.length)
                return already ? "Already at the first free time, " + when(already) : "There is no free time in the next 30 days";
            const text = moved.length === 1 ? "Planned for " + when(moved[0].before.planned_at) : "Planned " + titles(moved);
            return text + (full ? ", but there is no free time for " + full + " more" : "");
        });
    }

    /// At the same time if that is still to come, and else for the whole day.
    function moveToToday(entries) {
        reschedule(entries, (task, done, failed) => {
            const start = task.planned_at ? Items.at(today, Items.time(Items.parse(task.planned_at))) : null;
            const planned = start && start > (demo ? now : new Date()) ? { planned_at: start.toISOString(), planned_day: null } : { planned_at: null, planned_day: today };
            replan(task, planned, done, failed);
        }, moved => "Moved " + titles(moved) + " to today");
    }

    function dropDate(entries) {
        const dated = entries.filter(e => e?.start);
        reschedule(dated, (task, done, failed) => replan(task, { planned_at: null, planned_day: null }, done, failed), moved => "Dropped the date of " + titles(moved));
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

    /// Deletes a "calendar" or a "list" with everything in it.
    function removeParent(type, parent) {
        Seitond.call("delete_" + type, { id: parent.id }, deleted => {
            if (deleted)
                undoable(parent.name, "restore_" + type, deleted);
        });
    }

    function undoable(title, method, item) {
        Ui.say("Deleted " + title, "Undo", () => Seitond.call(method, item));
    }
}
