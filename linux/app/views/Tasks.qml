import QtQuick
import qs.blocks
import qs.components
import qs.services
import "../common/items.js" as Items

TwoPane {
    id: root

    readonly property bool tiles: Prefs.layout === "tiles"
    property string list: ""
    readonly property var ofList: tasks => list ? tasks.filter(task => task.list_id === list) : tasks
    readonly property var open: ofList(Planner.openTasks)
    /// Everything that was ever done, only read when it is shown.
    property var allDone: []
    /// How many of those to show, because there can be thousands.
    property int limit: 100
    readonly property var done: ofList(allDone)
    readonly property int count: Ui.showDone ? done.length : open.length
    readonly property var groups: Ui.showDone ? Items.doneGroups(done.slice(0, limit), Planner.settings, Planner.today) : Items.taskGroups(open, ofList(Planner.doneToday), Planner.settings, Planner.today)

    ratio: tiles ? 1.1 : 1.35
    showSide: Prefs.split

    Binding {
        target: Ui
        property: "columns"
        value: [Items.flatMap(root.groups, group => group.entries)]
    }

    // Something is always selected here, because the pane beside it is about
    // the selected task.
    onGroupsChanged: Qt.callLater(selectOne)
    Component.onCompleted: {
        loadDone();
        Qt.callLater(selectOne);
    }

    Connections {
        target: Ui
        function onShowDoneChanged() {
            root.limit = 100;
            root.loadDone();
        }
    }

    Connections {
        target: Planner
        function onRevisionChanged() {
            root.loadDone();
        }
    }

    function loadDone() {
        if (Ui.showDone && Seitond.ready)
            Seitond.call("done_tasks", { since: new Date(0).toISOString() }, result => {
                // Closed in the meantime.
                if (root)
                    root.allDone = result;
            });
    }

    function selectOne() {
        if (!Ui.entry && root.groups.length)
            Ui.selected = root.groups[0].entries[0].key;
    }

    main: Column {
        spacing: root.tiles ? Theme.gap : Theme.px(18)

        Flow {
            width: parent.width
            spacing: Theme.px(4)

            Label {
                height: Theme.control
                leftPadding: Theme.px(10)
                rightPadding: Theme.px(20)
                text: root.count + (Ui.showDone ? " done" : " open") + (root.count === 1 ? " task" : " tasks")
                size: 20
                font.weight: Font.Medium
            }

            Choice {
                options: [{ text: "Open", value: false }, { text: "Done", value: true }]
                value: Ui.showDone
                onChosen: value => Ui.showDone = value
            }

            // Two choices beside each other would look like one.
            Item {
                visible: Planner.lists.length > 1
                width: Theme.px(16)
                height: 1
            }

            Choice {
                visible: Planner.lists.length > 1
                options: [{ text: "All", value: "" }].concat(Planner.lists.map(l => ({ text: l.name, value: l.id })))
                value: root.list
                onChosen: value => root.list = value
            }
        }

        Panel {
            visible: root.groups.length === 0

            EntryList {
                empty: Ui.showDone ? "Nothing done yet" : "Nothing to do. Press c to add something."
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
            visible: Ui.showDone && root.done.length > root.limit
            width: parent.width
            text: "Show more"
            onClicked: root.limit += 100
        }
    }

    side: Details {}
}
