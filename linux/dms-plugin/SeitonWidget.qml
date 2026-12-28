import QtQuick
import Quickshell
import qs.Common
import qs.DCommon.Widgets
import qs.Modules.Plugins
import "items.js" as Items

/// What is going on now, in the bar, and what comes next, in its popout.
PluginComponent {
    id: root

    property var popoutService: null

    property var agenda: ({ occurrences: [], tasks: [] })
    property var calendars: []
    property var settings: ({ task_minutes: 30 })

    readonly property date now: clock.date
    readonly property string today: Items.dayOf(now)
    readonly property var entries: Items.entries(agenda, calendars, settings, today, true)
    readonly property var current: Items.current(entries, now)
    readonly property var upcoming: Items.upcoming(entries, now).slice(0, 3)
    readonly property string barText: {
        if (!connection.ready)
            return "Seiton is off";
        if (current)
            return current.title + " " + Items.length(Items.minutesBetween(now, current.end));
        const next = upcoming[0];
        return next && Items.dayOf(next.start) === today ? Items.time(next.start) + " " + next.title : "Free";
    }

    layerNamespacePlugin: "seiton"
    popoutWidth: 460

    onTodayChanged: load(["events"])

    function load(names) {
        if (!connection.ready)
            return;
        if (names.includes("calendars"))
            connection.call("calendars", null, result => calendars = result);
        if (names.includes("settings"))
            connection.call("settings", null, result => settings = result);
        if (names.includes("tasks") || names.includes("events"))
            connection.call("agenda", { from: today, days: 2 }, result => agenda = result);
    }

    function app(...call) {
        Quickshell.execDetached(["qs", "-c", "seiton", "ipc", "call", "seiton", ...call]);
    }

    SystemClock {
        id: clock

        precision: SystemClock.Minutes
    }

    Connection {
        id: connection

        onChanged: names => root.load(names)
        onFailed: message => console.warn("Seiton:", message)
    }

    pillRightClickAction: () => app("quickAdd")

    horizontalBarPill: Component {
        Row {
            spacing: Theme.spacingXS

            SeitonIcon {
                size: root.iconSize
                color: root.current ? Theme.primary : Theme.widgetIconColor
                anchors.verticalCenter: parent.verticalCenter
            }

            StyledText {
                text: root.barText
                width: Math.min(implicitWidth, 260)
                elide: Text.ElideRight
                font.pixelSize: root.textSize
                color: Theme.widgetTextColor
                anchors.verticalCenter: parent.verticalCenter
            }
        }
    }

    verticalBarPill: Component {
        SeitonIcon {
            size: root.iconSize
            color: root.current ? Theme.primary : Theme.widgetIconColor
        }
    }

    popoutContent: Component {
        Column {
            id: popout

            property var closePopout

            spacing: Theme.spacingM

            function open(...call) {
                root.app(...call);
                if (closePopout)
                    closePopout();
            }

            StyledRect {
                width: parent.width
                height: nowColumn.height + 2 * Theme.spacingL
                radius: Theme.cornerRadius
                color: Theme.cardSurface

                Column {
                    id: nowColumn

                    x: Theme.spacingL
                    y: Theme.spacingL
                    width: parent.width - 2 * x
                    spacing: Theme.spacingS

                    Item {
                        width: parent.width
                        height: Math.max(title.height, done.height)

                        StyledText {
                            id: title

                            width: parent.width - (done.visible ? done.width + Theme.spacingM : 0)
                            anchors.verticalCenter: parent.verticalCenter
                            text: root.current?.title ?? (connection.ready ? "Nothing right now" : "Seiton's background service isn't running")
                            wrapMode: Text.Wrap
                            font.pixelSize: Theme.fontSizeLarge
                            font.weight: Font.Medium
                            color: Theme.surfaceText
                        }

                        StyledRect {
                            id: done

                            visible: root.current?.type === "task"
                            anchors.right: parent.right
                            width: visible ? doneText.implicitWidth + 2 * Theme.spacingM : 0
                            height: 34
                            radius: Theme.cornerRadius
                            color: Theme.primary

                            StyledText {
                                id: doneText

                                anchors.centerIn: parent
                                text: "Done"
                                font.pixelSize: Theme.fontSizeMedium
                                color: Theme.primaryText
                            }

                            MouseArea {
                                anchors.fill: parent
                                cursorShape: Qt.PointingHandCursor
                                onClicked: connection.call("complete_task", { id: root.current.task.id })
                            }
                        }
                    }

                    Rectangle {
                        visible: root.current !== null
                        width: parent.width
                        height: 6
                        radius: 3
                        color: Theme.surfaceVariant

                        Rectangle {
                            width: root.current ? parent.width * Math.min(1, (root.now - root.current.start) / (root.current.end - root.current.start)) : 0
                            height: parent.height
                            radius: 3
                            color: Theme.primary
                        }
                    }

                    StyledText {
                        visible: root.current !== null
                        text: root.current ? Items.time(root.current.start) + "-" + Items.time(root.current.end) + ", " + Items.length(Items.minutesBetween(root.now, root.current.end)) + " left" : ""
                        font.pixelSize: Theme.fontSizeSmall
                        color: Theme.surfaceVariantText
                    }
                }
            }

            StyledRect {
                visible: root.upcoming.length > 0
                width: parent.width
                height: nextColumn.height + 2 * Theme.spacingS
                radius: Theme.cornerRadius
                color: Theme.cardSurface

                Column {
                    id: nextColumn

                    y: Theme.spacingS
                    width: parent.width

                    Repeater {
                        model: root.upcoming

                        Rectangle {
                            id: row

                            required property var modelData

                            width: parent.width
                            height: 42
                            color: rowMouse.containsMouse ? Theme.chipSurface : "transparent"

                            MouseArea {
                                id: rowMouse

                                anchors.fill: parent
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                onClicked: popout.open("select", Items.dayOf(row.modelData.start), row.modelData.key)
                            }

                            StyledText {
                                id: when

                                x: Theme.spacingL
                                width: 92
                                anchors.verticalCenter: parent.verticalCenter
                                text: Items.shortStart(row.modelData.start, root.today)
                                font.pixelSize: Theme.fontSizeMedium
                                color: Theme.primary
                            }

                            StyledText {
                                anchors {
                                    left: when.right
                                    right: parent.right
                                    rightMargin: Theme.spacingL
                                    verticalCenter: parent.verticalCenter
                                }
                                text: row.modelData.title
                                elide: Text.ElideRight
                                font.pixelSize: Theme.fontSizeMedium
                                color: Theme.surfaceText
                            }
                        }
                    }
                }
            }

            Row {
                width: parent.width
                spacing: Theme.spacingS

                Repeater {
                    model: [{ text: "Open Seiton", call: ["open", "agenda"] }, { text: "Create new", call: ["quickAdd"] }]

                    StyledRect {
                        id: button

                        required property var modelData

                        width: (parent.width - parent.spacing) / 2
                        height: 40
                        radius: Theme.cornerRadius
                        color: mouse.containsMouse ? Theme.chipSurface : Theme.cardSurface

                        StyledText {
                            anchors.centerIn: parent
                            text: button.modelData.text
                            font.pixelSize: Theme.fontSizeMedium
                            color: Theme.primary
                        }

                        MouseArea {
                            id: mouse

                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: popout.open(...button.modelData.call)
                        }
                    }
                }
            }
        }
    }
}
