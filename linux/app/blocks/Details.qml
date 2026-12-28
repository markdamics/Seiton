import QtQuick
import qs.components
import qs.services
import "../common/items.js" as Items

/// Everything about the selected task or event, and what to do with it.
Column {
    id: root

    readonly property var entry: Ui.entry
    readonly property var task: entry?.type === "task" ? entry.task : null
    readonly property var event: entry?.type === "event" ? entry.occurrence.event : null
    readonly property bool repeats: event !== null && (event.repeat !== null || event.replaces !== null)
    /// Set after the first click on Delete, for a repeating event.
    property bool deleting: false
    property var slots: []

    readonly property string notes: ((task ?? event)?.notes ?? "").trim()
    readonly property var facts: {
        // While the selection changes, only some of these are up to date.
        const item = task ?? event;
        if (!entry || !item)
            return [];
        const list = [];
        if (entry.start) {
            const day = Items.relativeDay(Items.dayOf(entry.start), Planner.today);
            const last = Items.dayOf(new Date(entry.end.getTime() - 1));
            const until = entry.allDay && last !== Items.dayOf(entry.start) ? " to " + Items.relativeDay(last, Planner.today) : "";
            list.push(["When", entry.allDay ? day + until : day + " " + Items.time(entry.start) + "-" + Items.time(entry.end)]);
        }
        if (task?.due)
            list.push(["Due", Items.relativeDay(task.due, Planner.today)]);
        if (event?.location)
            list.push(["Place", event.location]);
        if (task)
            list.push(["List", Planner.lists.find(l => l.id === task.list_id)?.name ?? ""]);
        else
            list.push(["Calendar", entry.label]);
        if (item.repeat || event?.replaces)
            list.push(["Repeats", item.repeat ? Items.repeatName(item.repeat.rule) : "Changed for this day only"]);
        if (item.reminders.length)
            list.push(["Reminder", item.reminders.map(r => Items.reminderName(r.minutes_before)).join(", ")]);
        return list;
    }

    visible: entry !== null
    width: parent ? parent.width : 0
    spacing: Prefs.layout === "tiles" ? Theme.gap : Theme.px(18)

    onTaskChanged: findSlots()
    Component.onCompleted: findSlots()

    Connections {
        target: Ui
        function onSelectedChanged() {
            root.deleting = false;
        }
    }

    /// Two free times today and two tomorrow.
    function findSlots() {
        slots = [];
        if (!task || task.completed_at)
            return;
        const id = task.id, minutes = task.minutes ?? Planner.settings.task_minutes;
        const found = {};
        for (const day of [Planner.today, Items.addDays(Planner.today, 1)]) {
            Seitond.call("suggest_starts", { day, minutes, limit: 2 }, starts => {
                if (root?.task?.id !== id)
                    return;
                found[day] = starts;
                root.slots = Items.flatMap(Object.keys(found).sort(), key => found[key]);
            });
        }
    }

    Panel {
        padding: tiles ? Theme.px(6) : Theme.px(18)

        Label {
            width: parent.width
            topPadding: Theme.px(4)
            bottomPadding: Theme.px(8)
            text: root.entry?.title ?? ""
            size: 20
            font.weight: Font.Medium
            font.strikeout: root.entry?.done ?? false
            wrapMode: Text.Wrap
            maximumLineCount: 4
        }

        Repeater {
            model: root.facts

            Item {
                id: fact

                required property var modelData

                width: parent.width
                height: Math.max(Theme.px(36), value.implicitHeight + Theme.px(12))

                Line {}

                Label {
                    id: name

                    height: parent.height
                    text: fact.modelData[0]
                    color: Theme.subtext
                }

                Label {
                    id: value

                    anchors.right: parent.right
                    width: parent.width - name.width - Theme.px(16)
                    height: parent.height
                    horizontalAlignment: Text.AlignRight
                    text: fact.modelData[1]
                    wrapMode: Text.Wrap
                }
            }
        }

        Line {
            visible: root.notes !== ""
        }

        Label {
            visible: root.notes !== ""
            width: parent.width
            topPadding: Theme.px(10)
            text: root.notes
            wrapMode: Text.Wrap
            elide: Text.ElideNone
            lineHeight: 1.25
        }

        Flow {
            width: parent.width
            topPadding: Theme.px(12)
            bottomPadding: Theme.px(4)
            spacing: Theme.px(8)

            Btn {
                visible: root.task !== null
                text: root.entry?.done ? "Not done" : "Mark done"
                primary: !root.entry?.done
                onClicked: Planner.toggleDone(root.entry)
            }

            Btn {
                text: "Edit"
                onClicked: Ui.edit(root.entry)
            }

            Btn {
                text: root.deleting ? "Only this one" : "Delete"
                danger: true
                onClicked: {
                    if (root.repeats && !root.deleting)
                        root.deleting = true;
                    else
                        Planner.remove(root.entry, false);
                }
            }

            Btn {
                visible: root.deleting
                text: "Every one"
                danger: true
                onClicked: Planner.remove(root.entry, true)
            }
        }
    }

    Panel {
        visible: root.task !== null
        title: "Steps"
        padding: tiles ? Theme.px(6) : Theme.px(18)

        Loader {
            width: parent.width
            active: root.task !== null
            sourceComponent: StepList {
                task: root.task
            }
        }

        Field {
            width: parent.width
            placeholder: "Add a step"
            leftSpace: Theme.px(34)
            rightSpace: 0
            border.width: input.activeFocus ? 1 : 0
            onAccepted: {
                if (text.trim())
                    Planner.addStep(root.task, text.trim());
                text = "";
            }

            Icon {
                anchors.verticalCenter: parent.verticalCenter
                name: "plus"
                color: Theme.faint
            }
        }
    }

    Panel {
        visible: root.task !== null && !root.entry.done && root.slots.length > 0
        title: root.entry?.start ? "Move to" : "Free times"
        padding: tiles ? Theme.px(6) : Theme.px(14)

        Grid {
            width: parent.width
            columns: 2
            spacing: Theme.px(8)

            Repeater {
                model: root.slots

                Btn {
                    required property string modelData

                    width: (parent.width - parent.spacing) / 2
                    text: Items.shortStart(Items.parse(modelData), Planner.today)
                    onClicked: Planner.planAt(root.task, modelData)
                }
            }
        }
    }
}
