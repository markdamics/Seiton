import QtQuick
import qs.components
import qs.services
import "../common/items.js" as Items

Item {
    id: root

    property string page: "Planning"
    readonly property var pages: ["Planning", "Reminders", "Calendars and lists", "Appearance", "Shortcuts"]
    readonly property var settings: Planner.settings

    Binding {
        target: Ui
        property: "columns"
        value: []
    }

    function change(name, value) {
        Planner.update("settings", settings, after => after[name] = value);
    }

    function minutesOptions(values, current) {
        const all = values.includes(current) ? values : values.concat([current]).sort((a, b) => a - b);
        return all.map(value => ({ text: Items.length(value), value }));
    }

    component Card: Panel {
        title: ""
        padding: Theme.px(20)
    }

    Scroll {
        anchors {
            top: parent.top
            bottom: parent.bottom
            horizontalCenter: parent.horizontalCenter
        }
        width: Math.min(parent.width, Theme.px(820))
        spacing: Theme.px(16)

        Flow {
            width: parent.width
            spacing: Theme.px(4)

            Repeater {
                model: root.pages

                Btn {
                    required property string modelData

                    flat: true
                    on: root.page === modelData
                    text: modelData
                    onClicked: root.page = modelData
                }
            }
        }

        Loader {
            width: parent.width
            sourceComponent: ({
                    "Planning": planning,
                    "Reminders": reminders,
                    "Calendars and lists": calendars,
                    "Appearance": appearance,
                    "Shortcuts": shortcuts
                })[root.page]
        }
    }

    Component {
        id: planning

        Card {
            FormRow {
                first: true
                label: "Day starts"
                note: "Free times are looked for between these hours"

                TimeField {
                    text: root.settings.day_start.slice(0, 5)
                    onAccepted: if (valid)
                        root.change("day_start", text.padStart(5, "0") + ":00")
                    input.onActiveFocusChanged: if (!input.activeFocus)
                        accepted()
                }
            }

            FormRow {
                label: "Day ends"

                TimeField {
                    text: root.settings.day_end.slice(0, 5)
                    onAccepted: if (valid)
                        root.change("day_end", text.padStart(5, "0") + ":00")
                    input.onActiveFocusChanged: if (!input.activeFocus)
                        accepted()
                }
            }

            FormRow {
                label: "Usual task length"

                Select {
                    options: root.minutesOptions([15, 30, 45, 60, 90], value)
                    value: root.settings.task_minutes
                    onChosen: value => root.change("task_minutes", value)
                }
            }

            FormRow {
                label: "Usual event length"

                Select {
                    options: root.minutesOptions([15, 30, 45, 60, 90, 120], value)
                    value: root.settings.event_minutes
                    onChosen: value => root.change("event_minutes", value)
                }
            }

            FormRow {
                label: "Week starts on"

                Choice {
                    options: [{ text: "Monday", value: "monday" }, { text: "Sunday", value: "sunday" }]
                    value: root.settings.week_start
                    onChosen: value => root.change("week_start", value)
                }
            }

            FormRow {
                label: "Show free time between items"

                Toggle {
                    on: Prefs.showFreeTime
                    label: "Show free time between items"
                    onToggled: Prefs.showFreeTime = !Prefs.showFreeTime
                }
            }
        }
    }

    Component {
        id: reminders

        Card {
            FormRow {
                first: true
                label: "Remind me before events"
                note: "For new events. Each one can have its own."

                Select {
                    options: [0, 5, 10, 15, 30, 60].map(value => ({ text: Items.reminderName(value), value }))
                    value: root.settings.event_reminder_minutes
                    otherText: Items.reminderName(value)
                    onChosen: value => root.change("event_reminder_minutes", value)
                }
            }

            FormRow {
                label: "Remind me when a task starts"
                note: "For new tasks"

                Toggle {
                    on: root.settings.remind_at_task_start
                    label: "Remind me when a task starts"
                    onToggled: root.change("remind_at_task_start", !on)
                }
            }
        }
    }

    Component {
        id: calendars

        Column {
            id: groups

            readonly property var colors: ["#17808c", "#c0553a", "#6b8f2a", "#3d6fc4", "#8a5cc2", "#b8860b", "#c2477f"]
            /// The id that Delete was clicked for once.
            property string deleting: ""

            spacing: Theme.px(16)

            Repeater {
                model: ["calendar", "list"]

                Panel {
                    id: group

                    required property string modelData
                    readonly property bool isCalendar: modelData === "calendar"
                    readonly property var items: isCalendar ? Planner.calendars : Planner.lists

                    title: isCalendar ? "Calendars" : "Lists"
                    padding: Theme.px(20)

                    Repeater {
                        model: group.items

                        FormRow {
                            id: row

                            required property var modelData
                            required property int index
                            readonly property bool sure: groups.deleting === modelData.id

                            first: index === 0
                            label: sure ? "Delete " + modelData.name + "?" : ""
                            note: sure ? (group.isCalendar ? "Every event in it is deleted too." : "Every task in it is deleted too.") : ""

                            Field {
                                visible: !row.sure
                                // What the colors and the button leave.
                                width: Math.max(Theme.px(120), row.width - Theme.px((group.isCalendar ? 210 : 0) + (group.items.length > 1 ? 96 : 0)))
                                text: row.modelData.name
                                invalid: text.trim() === ""
                                onAccepted: {
                                    const name = text.trim();
                                    if (!name || name === row.modelData.name)
                                        return;
                                    if (group.isCalendar)
                                        Planner.update("calendar", row.modelData, after => after.name = name);
                                    else
                                        Seitond.call("save_list", { id: row.modelData.id, name });
                                }
                                input.onActiveFocusChanged: if (!input.activeFocus)
                                    accepted()
                            }

                            Repeater {
                                model: group.isCalendar && !row.sure ? groups.colors : []

                                Rectangle {
                                    id: swatch

                                    required property string modelData
                                    readonly property bool chosen: row.modelData.color.toLowerCase() === modelData

                                    anchors.verticalCenter: parent.verticalCenter
                                    width: Theme.px(22)
                                    height: width
                                    radius: Math.min(Theme.innerRadius, 6)
                                    color: Theme.calendarText(modelData)
                                    border.width: chosen ? 3 : 0
                                    border.color: Theme.text

                                    TapHandler {
                                        onTapped: Planner.update("calendar", row.modelData, after => after.color = swatch.modelData)
                                    }
                                }
                            }

                            Btn {
                                visible: row.sure
                                text: "Keep"
                                onClicked: groups.deleting = ""
                            }

                            Btn {
                                // Something has to be left for new items.
                                visible: group.items.length > 1
                                text: "Delete"
                                danger: true
                                flat: !row.sure
                                onClicked: {
                                    if (row.sure)
                                        Planner.removeParent(group.modelData, row.modelData);
                                    groups.deleting = row.sure ? "" : row.modelData.id;
                                }
                            }
                        }
                    }

                    Field {
                        width: parent.width
                        border.width: input.activeFocus ? 1 : 0
                        leftSpace: Theme.px(34)
                        placeholder: group.isCalendar ? "Add a calendar" : "Add a list"
                        onAccepted: {
                            const name = text.trim();
                            if (!name)
                                return;
                            const item = { id: Items.newId(), name };
                            if (group.isCalendar) {
                                const used = group.items.map(c => c.color.toLowerCase());
                                item.color = groups.colors.find(c => !used.includes(c)) ?? groups.colors[0];
                                item.visible = true;
                            }
                            Seitond.call("save_" + group.modelData, item);
                            text = "";
                        }

                        Icon {
                            anchors.verticalCenter: parent.verticalCenter
                            name: "plus"
                            color: Theme.faint
                        }
                    }
                }
            }
        }
    }

    Component {
        id: appearance

        Card {
            FormRow {
                first: true
                label: "Window layout"
                note: Prefs.layout === "tiles" ? "Best with the keyboard" : "Best with a mouse"

                Choice {
                    options: [{ text: "Sidebar", value: "sidebar" }, { text: "Tiles", value: "tiles" }]
                    value: Prefs.layout
                    onChosen: value => Prefs.layout = value
                }
            }

            FormRow {
                label: "Follow desktop theme"
                note: Theme.shell ? "Colors from DankMaterialShell, gaps and corners from Hyprland" : "DankMaterialShell's colors weren't found"

                Toggle {
                    on: Prefs.followDesktop
                    label: "Follow desktop theme"
                    onToggled: Prefs.followDesktop = !Prefs.followDesktop
                }
            }

            FormRow {
                visible: !Theme.useShell
                label: "Mode"

                Choice {
                    options: [{ text: "Dark", value: true }, { text: "Light", value: false }]
                    value: Prefs.dark
                    onChosen: value => Prefs.dark = value
                }
            }

            FormRow {
                label: "Window opacity"

                Select {
                    options: [60, 70, 80, 90, 100].map(value => ({ text: value + "%", value }))
                    value: Prefs.opacity
                    otherText: value + "%"
                    onChosen: value => Prefs.opacity = value
                }
            }

            FormRow {
                label: "Density"

                Choice {
                    options: [{ text: "Compact", value: true }, { text: "Comfortable", value: false }]
                    value: Prefs.compact
                    onChosen: value => Prefs.compact = value
                }
            }

            FormRow {
                label: "Text size"

                Select {
                    options: [12, 13, 14, 15, 16, 17, 18].map(value => ({ text: value + " px", value }))
                    value: Prefs.textSize
                    otherText: value + " px"
                    onChosen: value => Prefs.textSize = value
                }
            }
        }
    }

    Component {
        id: shortcuts

        Card {
            Repeater {
                model: [
                    ["Agenda, Calendar, Tasks", "1 2 3"],
                    ["Settings", ","],
                    ["Search", "/"],
                    ["Create new", "c"],
                    ["Move the selection", "h j k l"],
                    ["Previous and next days", "[ ]"],
                    ["Back to today", "t"],
                    ["Go to a day", "g"],
                    ["Calendar by week or month", "v"],
                    ["Mark done", "x"],
                    ["Plan at the first free time", "p"],
                    ["Move to today", "m"],
                    ["Drop the date", "u"],
                    ["Open or done tasks", "d"],
                    ["Edit", "Enter"],
                    ["Delete", "Delete"],
                    ["Show or hide the side pane", "s"],
                    ["Switch between Sidebar and Tiles", "Ctrl+L"],
                    ["Close the window", "Ctrl+W"]
                ]

                FormRow {
                    required property var modelData
                    required property int index

                    first: index === 0
                    label: modelData[0]

                    Repeater {
                        model: modelData[1].split(" ")

                        KeyHint {
                            required property string modelData

                            text: modelData
                        }
                    }
                }
            }

            Label {
                width: parent.width
                topPadding: Theme.px(12)
                bottomPadding: Theme.px(8)
                text: "Shortcuts that work everywhere, such as the one for quick add, are set in Hyprland's config."
                size: 13
                color: Theme.subtext
                wrapMode: Text.Wrap
            }
        }
    }
}
