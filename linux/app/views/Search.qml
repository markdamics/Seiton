import QtQuick
import qs.blocks
import qs.components
import qs.services
import "../common/items.js" as Items

TwoPane {
    id: root

    readonly property string query: Ui.searchText.trim()
    property string kind: "all"
    property var tasks: []
    /// Of each event that was found, the occurrence that comes next. What is
    /// done to a result is done to that one.
    property var events: []
    readonly property var groups: [
        { name: "Tasks", kind: "tasks", entries: tasks.map(Planner.entryOf) },
        { name: "Events", kind: "events", entries: events.map(occurrence => Items.eventEntry(occurrence, Planner.calendars.find(c => c.id === occurrence.event.calendar_id))) }
    ].filter(group => group.entries.length && (kind === "all" || kind === group.kind))
    readonly property int count: groups.reduce((sum, group) => sum + group.entries.length, 0)

    ratio: 1.35
    showSide: Prefs.split

    Binding {
        target: Ui
        property: "columns"
        value: [Items.flatMap(root.groups, group => group.entries)]
    }

    onQueryChanged: wait.restart()
    Component.onCompleted: load()

    Connections {
        target: Planner
        function onRevisionChanged() {
            root.load();
        }
    }

    // Not for every letter of a word that is typed quickly.
    Timer {
        id: wait

        interval: 80
        onTriggered: root.load()
    }

    function load() {
        find("task", "task", items => tasks = items);
        find("event", "next_occurrence", items => events = items);
    }

    /// `method` gets what to show for the id of a result.
    function find(kind, method, done) {
        const asked = query;
        if (!asked) {
            done([]);
            return;
        }
        Seitond.call("search", { kind, text: asked, limit: 30 }, hits => {
            // Closed in the meantime.
            if (!root)
                return;
            const items = [];
            let missing = hits.length;
            const finish = () => {
                if (asked === root?.query)
                    done(items.filter(item => item));
            };
            if (!missing)
                finish();
            hits.forEach((hit, i) => Seitond.call(method, { id: hit.item.id }, item => {
                items[i] = item;
                if (--missing === 0)
                    finish();
            }));
        });
    }

    main: Column {
        spacing: Prefs.layout === "tiles" ? Theme.gap : Theme.px(18)

        Flow {
            width: parent.width
            spacing: Theme.px(4)

            Label {
                height: Theme.control
                leftPadding: Theme.px(10)
                rightPadding: Theme.px(20)
                text: !root.query ? "Type to search" : root.count === 1 ? "1 result" : root.count + " results"
                size: 20
                font.weight: Font.Medium
            }

            Choice {
                options: [{ text: "All", value: "all" }, { text: "Tasks", value: "tasks" }, { text: "Events", value: "events" }]
                value: root.kind
                onChosen: value => root.kind = value
            }
        }

        Repeater {
            model: root.groups

            Panel {
                required property var modelData

                title: modelData.name
                entries: modelData.entries

                EntryList {
                    rows: modelData.entries
                }
            }
        }

        Btn {
            visible: root.query !== ""
            width: parent.width
            icon: "plus"
            text: "Create task \"" + root.query + "\""
            onClicked: Seitond.call("quick_add_task", { text: root.query, list_id: Planner.usualParent("task") }, task => {
                Ui.selected = "task:" + task.id;
                Ui.say("Added " + task.title);
            })
        }
    }

    side: Details {}
}
