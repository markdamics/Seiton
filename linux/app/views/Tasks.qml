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
    readonly property var groups: Items.taskGroups(open, ofList(Planner.doneToday), Planner.settings, Planner.today)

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
    Component.onCompleted: Qt.callLater(selectOne)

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
                text: root.open.length + (root.open.length === 1 ? " open task" : " open tasks")
                size: 20
                font.weight: Font.Medium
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
                empty: "Nothing to do. Press c to add something."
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
    }

    side: Details {}
}
