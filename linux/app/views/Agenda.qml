import QtQuick
import qs.blocks
import qs.components
import qs.services
import "../common/items.js" as Items

TwoPane {
    id: root

    readonly property bool tiles: Prefs.layout === "tiles"
    readonly property bool isToday: Ui.day === Planner.today
    readonly property var entries: Items.onDay(agenda.entries, Ui.day)
    /// Only today, which is when something can be done about them.
    readonly property var unfinished: isToday ? Planner.unfinished : []
    /// The Sidebar layout shows what is going on above the list instead of in it.
    readonly property var now: isToday ? Planner.current : null
    readonly property var rows: {
        const all = Prefs.showFreeTime ? Items.withGaps(entries, Planner.now) : entries;
        return tiles || !now ? all : all.filter(row => row.key !== now.key);
    }

    ratio: tiles ? 1.1 : 1.8
    showSide: Prefs.split

    Binding {
        target: Ui
        property: "columns"
        value: [root.unfinished.concat(root.entries), Planner.looseTasks]
    }

    AgendaData {
        id: agenda

        from: Ui.day
        days: 3
    }

    main: Column {
        spacing: root.spacing

        NowCard {
            visible: !root.tiles && root.now !== null
        }

        Unfinished {
            visible: root.unfinished.length > 0
        }

        Panel {
            title: Items.relativeDay(Ui.day, Planner.today)
            hint: root.tiles ? Items.longDay(Ui.day) : ""
            entries: root.entries

            EntryList {
                rows: root.rows
                lead: "time"
                highlighted: root.tiles && root.now ? root.now.key : ""
                empty: root.now ? "Nothing else planned" : "Nothing planned"
            }
        }
    }

    side: Column {
        spacing: root.spacing

        NowCard {
            visible: root.tiles && root.now !== null
        }

        // Above the details, so that rows don't move away when clicked.
        Panel {
            title: "Any time"
            entries: Planner.looseTasks

            EntryList {
                rows: Planner.looseTasks
                empty: "Every task has a time"
            }
        }

        Details {
            id: details

            // A long list above can push it out of view.
            readonly property string shown: entry && !Planner.looseTasks.some(e => e.key === entry.key) ? entry.key : ""

            onShownChanged: if (shown)
                Qt.callLater(() => root.reveal(details))
        }

        Upcoming {
            day: Ui.day
            entries: agenda.entries
        }

        CalendarToggles {
            visible: root.tiles
        }
    }

    readonly property int spacing: tiles ? Theme.gap : Theme.px(22)
}
