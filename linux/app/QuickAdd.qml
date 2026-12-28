import QtQuick
import Quickshell
import Quickshell.Wayland
import qs.blocks
import qs.components
import qs.services
import "common/items.js" as Items

/// Adds a task or an event from one line, over everything else.
PanelWindow {
    id: root

    anchors {
        top: true
        bottom: true
        left: true
        right: true
    }
    color: "transparent"
    exclusionMode: ExclusionMode.Ignore
    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.namespace: "seiton-quick-add"
    WlrLayershell.keyboardFocus: WlrKeyboardFocus.Exclusive

    property bool isTask: true
    /// What seitond read in the text.
    property var parsed: null
    property var slots: []
    property string error: ""
    /// The new item's own id. Trying again after an error then can't add it
    /// twice, even if it was saved the first time.
    property string itemId: Items.newId()
    /// Waiting for seitond to add it.
    property bool adding: false

    // Chosen below the text. These win over what is in it, and undefined
    // means that nothing was chosen.
    property var slot
    property var chosenDay
    property bool chosenAllDay: false
    property var chosenMinutes
    property var chosenParent
    property var chosenReminder
    property var chosenRule

    readonly property string rule: chosenRule ?? parsed?.repeat?.rule ?? ""
    readonly property var parents: isTask ? Planner.lists : Planner.calendars
    readonly property var parentId: chosenParent ?? Planner.usualParent(isTask ? "task" : "event")
    /// The day in the text or the one chosen, if any.
    readonly property var givenDay: chosenDay ?? parsed?.date ?? parsed?.due
    /// The day the user was looking at.
    readonly property string viewedDay: Ui.quickAddDay || Planner.today
    readonly property string day: givenDay ?? viewedDay
    /// How seitond is told about that day. Without one, a time that has passed
    /// today is for tomorrow.
    readonly property var parseDay: Ui.quickAddDay || null
    readonly property int minutes: chosenMinutes ?? parsed?.minutes ?? (isTask ? Planner.settings.task_minutes : Planner.settings.event_minutes)
    readonly property var start: chosenAllDay ? null : slot ? Items.parse(slot) : parsed?.time ? Items.at(day, parsed.time.slice(0, 5)) : null
    readonly property bool allDay: chosenAllDay || !isTask && !start && !!givenDay
    readonly property bool ready: input.text.trim() !== "" && (isTask || start !== null || allDay) && (!rule || repeat.valid) && dayField.valid && (chosenAllDay || startField.valid && endField.valid)
    readonly property string summary: {
        if (!input.text.trim())
            return isTask ? "Try: Call the bank tomorrow 14:00 for 20 min" : "Try: Dinner with Anna Friday 19:00";
        if (start)
            return Items.relativeDay(Items.dayOf(start), Planner.today) + " " + Items.time(start) + "-" + Items.time(Items.later(start, minutes));
        if (allDay)
            return Items.relativeDay(day, Planner.today) + ", all day";
        if (!isTask)
            return "Events need a day or a time";
        const due = chosenDay ?? parsed?.due ?? parsed?.date;
        return due ? Items.dueText(due, Planner.today) + ", no time yet" : "No time yet";
    }
    readonly property string slotRequest: [day, minutes, Planner.revision].join(" ")

    onSlotRequestChanged: findSlots()
    onDayChanged: {
        slot = undefined;
        showTimes();
    }
    onStartChanged: showTimes()
    onMinutesChanged: showTimes()
    Component.onCompleted: {
        findSlots();
        showTimes();
        input.focusInput();
    }

    function findSlots() {
        const asked = slotRequest;
        Seitond.call("suggest_starts", { day, minutes, limit: 3 }, starts => {
            // root is null once this is closed.
            if (asked === root?.slotRequest)
                root.slots = starts;
        });
    }

    /// Fills in the fields, except for the one that is being typed in.
    function showTimes() {
        const show = (field, text) => {
            if (!field.input.activeFocus)
                field.text = text;
        };
        show(dayField, day);
        show(startField, start ? Items.time(start) : "");
        show(endField, start ? Items.time(Items.later(start, minutes)) : "");
    }

    function chooseDay(text) {
        if (!Items.isDay(text))
            return;
        // Keep the time, which belongs to the day before.
        const time = slot ? Items.time(Items.parse(slot)) : null;
        chosenDay = text;
        if (time)
            slot = Items.at(text, time).toISOString();
    }

    function chooseStart(text) {
        if (text === "")
            slot = undefined;
        else if (Items.isTime(text))
            slot = Items.at(day, text).toISOString();
    }

    function chooseEnd(text) {
        if (start && Items.isTime(text))
            chosenMinutes = Items.minutesUntil(start, text);
    }

    function toggleAllDay() {
        if (!allDay) {
            chosenAllDay = true;
            return;
        }
        chosenAllDay = false;
        // An event with only a day would still be all day.
        if (!isTask && !start)
            slot = Items.at(day, Planner.settings.day_start).toISOString();
    }

    function read() {
        const text = input.text;
        error = "";
        if (!text.trim()) {
            parsed = null;
            return;
        }
        Seitond.call("parse_quick_add", { text, day: parseDay }, result => {
            if (!root || text !== input.text)
                return;
            // A time in the text that is newer than the choice.
            if (result.time !== parsed?.time) {
                slot = undefined;
                chosenAllDay = false;
            }
            if (result.date !== parsed?.date || result.due !== parsed?.due)
                chosenDay = undefined;
            parsed = result;
        });
    }

    function switchType() {
        isTask = !isTask;
        itemId = Items.newId();
        chosenParent = undefined;
        chosenReminder = undefined;
    }

    function close() {
        Ui.quickAdd = false;
    }

    function add() {
        if (!ready || adding)
            return;
        // seitond fills in what isn't chosen here. It can't read a chosen day
        // for an event, so that is added to the text.
        let text = input.text;
        if (!isTask && !parsed?.date && !parsed?.due)
            text += " " + day;
        const params = { text, day: parseDay };
        params[isTask ? "list_id" : "calendar_id"] = parentId;
        const type = isTask ? "task" : "event", failed = message => {
            if (!root)
                return;
            adding = false;
            error = message;
        };
        adding = true;
        // Saved only once it is complete.
        Seitond.call("draft_" + type, params, before => {
            // Closed in the meantime.
            if (!root)
                return;
            const after = Items.copy(before);
            after.id = itemId;
            after.title = parsed?.title ?? before.title;
            if (isTask) {
                if (allDay) {
                    after.planned_at = null;
                    after.planned_day = day;
                    // Without a time, seitond takes the day for the last one.
                    after.due = parsed?.due ?? null;
                    after.reminders = [];
                } else if (start && (slot || chosenDay)) {
                    after.planned_at = start.toISOString();
                } else if (chosenDay) {
                    after.due = chosenDay;
                }
                if (chosenMinutes !== undefined)
                    after.minutes = chosenMinutes;
            } else if (allDay) {
                after.time = { type: "all_day", start: day, days: 1 };
                after.reminders = [];
            } else if (slot || chosenDay) {
                after.time = { type: "timed", start: Planner.zoned(start), minutes };
                if (before.time.type === "all_day")
                    after.reminders = [{ minutes_before: Planner.settings.event_reminder_minutes }];
            } else if (after.time.type === "timed") {
                after.time.minutes = minutes;
            }
            if (chosenReminder !== undefined)
                after.reminders = chosenReminder === null ? [] : [{ minutes_before: chosenReminder }];
            if (chosenRule !== undefined)
                after.repeat = Items.withRule(before.repeat, chosenRule);
            Seitond.call("save_" + type, after, () => {
                Ui.say("Added " + after.title);
                if (!root)
                    return;
                if (chosenParent)
                    Prefs[isTask ? "list" : "calendar"] = chosenParent;
                close();
            }, failed);
        }, failed);
    }

    MouseArea {
        anchors.fill: parent
        onClicked: root.close()
    }

    Rectangle {
        id: box

        anchors.horizontalCenter: parent.horizontalCenter
        y: Math.max(Theme.gap, Math.min(parent.height * 0.18, parent.height - height - Theme.gap))
        width: Math.min(parent.width - 2 * Theme.gap, Theme.px(760))
        height: column.height + 2 * column.y
        radius: Theme.radius
        color: Theme.popup
        border.width: 2
        border.color: Theme.accent

        MouseArea {
            anchors.fill: parent
        }

        FocusScope {
            anchors.fill: parent
            focus: true

            Keys.onEscapePressed: root.close()

            Column {
                id: column

                x: Theme.px(20)
                y: Theme.px(18)
                width: parent.width - 2 * x
                spacing: Theme.px(16)

                Item {
                    width: parent.width
                    height: Theme.control

                    Label {
                        height: parent.height
                        text: root.isTask ? "New task" : "New event"
                        size: 18
                        font.weight: Font.Medium
                    }

                    Choice {
                        anchors.right: parent.right
                        options: [{ text: "Task", value: true }, { text: "Event", value: false }]
                        value: root.isTask
                        onChosen: value => {
                            if (value !== root.isTask)
                                root.switchType();
                            input.focusInput();
                        }
                    }
                }

                Field {
                    id: input

                    width: parent.width
                    implicitHeight: Theme.px(58)
                    size: 18
                    placeholder: root.isTask ? "What do you want to do?" : "What happens, and when?"
                    onTextChanged: root.read()
                    onAccepted: root.add()
                    tabHandled: true
                    onTabbed: root.switchType()
                }

                Label {
                    width: parent.width
                    text: root.error || root.summary
                    color: root.error ? Theme.error : root.start || root.allDay ? Theme.accent : Theme.subtext
                }

                Column {
                    width: parent.width
                    spacing: Theme.px(10)

                    Label {
                        text: Items.relativeDay(root.day, Planner.today)
                        size: 14
                        color: Theme.faint
                    }

                    DayBar {
                        width: parent.width
                        day: root.day
                        start: root.start
                        minutes: root.minutes
                    }

                    Row {
                        visible: root.slots.length > 0
                        width: parent.width
                        spacing: Theme.px(8)

                        Repeater {
                            model: root.slots

                            Btn {
                                required property string modelData
                                readonly property var from: Items.parse(modelData)

                                width: (parent.width - 2 * parent.spacing) / 3
                                on: root.slot === modelData
                                text: Items.time(from) + "-" + Items.time(new Date(from.getTime() + root.minutes * Items.MINUTE))
                                onClicked: {
                                    root.chosenAllDay = false;
                                    root.slot = on ? undefined : modelData;
                                    input.focusInput();
                                }
                            }
                        }
                    }
                }

                Flow {
                    width: parent.width
                    spacing: Theme.px(8)

                    DayField {
                        id: dayField

                        onEdited: root.chooseDay(text)
                        onAccepted: root.add()
                        input.onActiveFocusChanged: root.showTimes()
                    }

                    TimeField {
                        id: startField

                        visible: !root.chosenAllDay
                        optional: true
                        onEdited: root.chooseStart(text)
                        onAccepted: root.add()
                        input.onActiveFocusChanged: root.showTimes()
                    }

                    Label {
                        visible: !root.chosenAllDay
                        height: Theme.control
                        text: "to"
                        color: Theme.subtext
                    }

                    TimeField {
                        id: endField

                        visible: !root.chosenAllDay
                        enabled: root.start !== null
                        opacity: enabled ? 1 : 0.45
                        optional: root.start === null
                        onEdited: root.chooseEnd(text)
                        onAccepted: root.add()
                        input.onActiveFocusChanged: root.showTimes()
                    }

                    Btn {
                        text: "All day"
                        on: root.allDay
                        onClicked: root.toggleAllDay()
                    }
                }

                Flow {
                    width: parent.width
                    spacing: Theme.px(8)

                    Select {
                        visible: !root.allDay
                        icon: "clock"
                        options: [15, 30, 45, 60, 90, 120, 180].map(value => ({ text: Items.length(value), value }))
                        value: root.minutes
                        otherText: Items.length(root.minutes)
                        onChosen: value => root.chosenMinutes = value
                    }

                    Select {
                        icon: root.isTask ? "tasks" : "calendar"
                        options: root.parents.map(p => ({ text: p.name, value: p.id }))
                        value: root.parentId
                        onChosen: value => root.chosenParent = value
                    }

                    Select {
                        readonly property var usual: root.allDay ? null : root.isTask ? (Planner.settings.remind_at_task_start ? 0 : null) : Planner.settings.event_reminder_minutes

                        options: [null, 0, 5, 10, 15, 30, 60, 1440].map(value => ({ text: Items.reminderName(value), value }))
                        value: root.chosenReminder === undefined ? usual : root.chosenReminder
                        otherText: Items.reminderName(value)
                        onChosen: value => root.chosenReminder = value
                    }

                    Select {
                        options: Items.REPEATS.map(r => ({ text: r.rule ? r.name : "Doesn't repeat", value: r.rule }))
                        value: Items.endlessRule(root.rule)
                        otherText: Items.repeatName(value)
                        onChosen: value => root.chosenRule = Items.changeRule(root.rule, value)
                    }
                }

                RepeatFields {
                    id: repeat

                    visible: root.rule !== ""
                    width: parent.width
                    rule: root.rule
                    day: root.start || root.allDay || root.givenDay ? root.day : ""
                    onChosen: rule => root.chosenRule = rule
                }

                Item {
                    width: parent.width
                    height: Theme.control

                    Row {
                        anchors.verticalCenter: parent.verticalCenter
                        spacing: Theme.px(8)

                        KeyHint {
                            text: "Tab"
                        }

                        Label {
                            text: "task or event"
                            size: 13
                            color: Theme.subtext
                            rightPadding: Theme.px(12)
                        }

                        KeyHint {
                            text: "Esc"
                        }

                        Label {
                            text: "close"
                            size: 13
                            color: Theme.subtext
                        }
                    }

                    Btn {
                        anchors.right: parent.right
                        text: "Add"
                        primary: true
                        enabled: root.ready
                        onClicked: root.add()
                    }
                }
            }
        }
    }
}
