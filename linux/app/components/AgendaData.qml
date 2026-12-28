import QtQuick
import qs.services
import "../common/items.js" as Items

/// What happens in some days, kept up to date.
QtObject {
    id: root

    required property string from
    required property int days
    /// The user can hide tasks from the calendar.
    property bool showTasks: Prefs.showTasks

    property var result: ({ occurrences: [], tasks: [] })
    readonly property var entries: Items.entries(result, Planner.calendars, Planner.settings, Planner.today, showTasks)
    readonly property string request: from + " " + days + " " + Planner.revision

    onRequestChanged: load()
    Component.onCompleted: load()

    function load() {
        const asked = request;
        if (!Seitond.ready)
            return;
        Seitond.call("agenda", { from, days }, answer => {
            // The user may have moved on to other days, or closed the view, and
            // then root is null.
            if (asked === root?.request)
                root.result = answer;
        });
    }
}
