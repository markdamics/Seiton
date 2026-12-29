pragma Singleton

import QtQuick
import Quickshell
import "../common/items.js" as Items

/// What is on screen and what is selected.
Singleton {
    id: root

    property bool open: false
    property bool quickAdd: false
    /// The day that quick add starts with, or empty for today.
    property string quickAddDay: ""
    /// What is in its field when it opens.
    property string quickAddText: ""

    /// "agenda", "calendar", "tasks", "search" or "settings"
    property string view: "agenda"
    /// Empty for today, also after midnight.
    property string chosenDay: ""
    readonly property string day: chosenDay || Planner.today
    /// How many days the calendar has room for.
    property int calendarDays: 7
    property string searchText: ""
    /// Whether the tasks view shows what is done instead of what is open.
    property bool showDone: false

    /// What the view shows, as lists of entries from left to right. Set by the
    /// view, and used to move the selection.
    property var columns: []
    property string selected: ""
    readonly property var entry: find(selected)

    /// The item in the editor: { type: "task" or "event", before, occurrence }.
    /// `before` is null for a new one.
    property var editing: null

    property string message: ""
    property string messageAction: ""
    property var messageDone: null

    signal focusSearch
    /// Opens the month to choose a day from.
    signal chooseDay

    function find(key) {
        for (const column of columns) {
            for (const entry of column) {
                if (entry.key === key)
                    return entry;
            }
        }
        return null;
    }

    function go(name) {
        if (view === name)
            return;
        view = name;
        editing = null;
    }

    /// Opens quick add for the day on screen.
    function create() {
        const dated = view === "agenda" || view === "calendar";
        // Nothing new is planned for the past.
        quickAddDay = dated && Items.daysBetween(Planner.today, day) > 0 ? day : "";
        quickAddText = "";
        quickAdd = true;
    }

    function showDay(day) {
        chosenDay = day === Planner.today ? "" : day;
    }

    /// By days in the agenda, and by weeks or months in the calendar.
    function step(count) {
        if (view === "agenda")
            showDay(Items.addDays(day, count));
        else if (view === "calendar" && Prefs.month)
            showDay(Items.addMonths(day, count));
        else if (view === "calendar")
            showDay(Items.addDays(day, calendarDays * count));
    }

    function move(across, down) {
        const x = columns.findIndex(column => column.some(e => e.key === selected));
        if (x < 0) {
            const first = columns.find(column => column.length);
            selected = first ? first[0].key : "";
            return;
        }
        const column = columns[x], y = column.findIndex(e => e.key === selected);
        if (down) {
            selected = column[Math.max(0, Math.min(column.length - 1, y + down))].key;
            return;
        }
        for (let i = x + across; i >= 0 && i < columns.length; i += across) {
            if (columns[i].length) {
                // The closest in time, where there is one.
                const from = column[y].start, to = columns[i];
                const minutes = date => date.getHours() * 60 + date.getMinutes();
                const distance = e => from && e.start ? Math.abs(minutes(e.start) - minutes(from)) : 0;
                selected = to.reduce((a, b) => distance(b) < distance(a) ? b : a).key;
                return;
            }
        }
    }

    function edit(entry) {
        if (!entry)
            return;
        editing = entry.type === "task" ? { type: "task", before: entry.task } : {
            type: "event",
            before: entry.occurrence.event,
            occurrence: entry.occurrence
        };
    }

    function say(text, action, done) {
        message = text;
        messageAction = action || "";
        messageDone = done || null;
        hide.restart();
    }

    function dismiss() {
        message = "";
        messageDone = null;
    }

    Timer {
        id: hide

        interval: root.messageAction ? 8000 : 5000
        onTriggered: root.dismiss()
    }
}
