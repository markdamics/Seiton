import QtQuick
import qs.blocks
import qs.components
import qs.services
import "common/items.js" as Items

Item {
    id: root

    /// Only icons in a narrow window.
    readonly property bool narrow: width < Theme.px(980)
    readonly property var places: [
        { view: "agenda", name: "Agenda", note: Planner.leftToday + " left today" },
        { view: "calendar", name: "Calendar", note: Prefs.month ? Items.monthName(Ui.day) + " " + Ui.day.slice(0, 4) : Items.weekRange(Items.startOfWeek(Ui.day, Planner.settings.week_start)) },
        { view: "tasks", name: "Tasks", note: Planner.openTasks.length + " open" }
    ]

    Column {
        id: side

        x: Theme.px(14)
        y: Theme.px(14)
        width: Theme.px(root.narrow ? 58 : 270)
        spacing: Theme.px(14)

        Logo {
            x: root.narrow ? (parent.width - width) / 2 : Theme.px(4)
            height: Theme.px(46)
            symbolOnly: root.narrow
        }

        SearchField {
            visible: !root.narrow
            width: parent.width
            implicitHeight: Theme.px(46)
        }

        Btn {
            visible: root.narrow
            width: parent.width
            implicitHeight: Theme.px(46)
            icon: "search"
            Accessible.name: "Search"
            onClicked: Ui.go("search")
        }

        Panel {
            Repeater {
                model: root.places

                Rectangle {
                    id: place

                    required property var modelData
                    required property int index
                    readonly property bool current: Ui.view === modelData.view

                    width: parent.width
                    height: Theme.px(62)
                    radius: Theme.innerRadius
                    color: current ? Theme.selected : hover.hovered ? Theme.alpha(Theme.selected, 0.4) : "transparent"

                    Accessible.role: Accessible.PageTab
                    Accessible.name: modelData.name
                    Accessible.selected: current
                    Accessible.onPressAction: Ui.go(modelData.view)

                    Icon {
                        x: Theme.px(18)
                        anchors.verticalCenter: parent.verticalCenter
                        name: place.modelData.view
                        color: place.current ? Theme.accent : Theme.subtext
                    }

                    Column {
                        visible: !root.narrow
                        x: Theme.px(56)
                        width: parent.width - x - Theme.px(10)
                        anchors.verticalCenter: parent.verticalCenter

                        Label {
                            width: parent.width
                            text: place.modelData.name
                        }

                        Label {
                            width: parent.width
                            text: place.modelData.note
                            size: 13
                            color: Theme.subtext
                        }
                    }

                    HoverHandler {
                        id: hover

                        cursorShape: Qt.PointingHandCursor
                    }

                    TapHandler {
                        onTapped: Ui.go(place.modelData.view)
                    }
                }
            }
        }
    }

    Scroll {
        visible: !root.narrow
        x: side.x
        anchors {
            top: side.bottom
            topMargin: Theme.px(14)
            bottom: settings.top
            bottomMargin: Theme.px(14)
        }
        width: side.width

        CalendarToggles {}
    }

    Btn {
        id: settings

        x: side.x
        anchors {
            bottom: parent.bottom
            bottomMargin: Theme.px(14)
        }
        width: side.width
        icon: "settings"
        text: root.narrow ? "" : "Settings"
        Accessible.name: "Settings"
        on: Ui.view === "settings"
        onClicked: Ui.go("settings")
    }

    Item {
        id: top

        anchors {
            left: side.right
            leftMargin: Theme.px(20)
            right: parent.right
            rightMargin: Theme.px(14)
        }
        y: Theme.px(14)
        height: Theme.px(46)

        DayButtons {
            id: arrows

            anchors.verticalCenter: parent.verticalCenter
        }

        SearchField {
            visible: root.narrow && Ui.view === "search"
            width: parent.width - actions.width - Theme.px(14)
            height: parent.height
        }

        Label {
            anchors {
                left: arrows.visible ? arrows.right : parent.left
                leftMargin: Theme.px(12)
                right: actions.left
                rightMargin: Theme.px(12)
            }
            visible: !(root.narrow && Ui.view === "search")
            height: parent.height
            size: 18
            font.weight: Font.Medium
            text: ({
                    agenda: Items.longDay(Ui.day),
                    calendar: Items.monthName(Ui.day) + " " + Ui.day.slice(0, 4),
                    tasks: "Tasks",
                    search: "Search",
                    settings: "Settings"
                })[Ui.view]
        }

        Row {
            id: actions

            anchors {
                right: parent.right
                verticalCenter: parent.verticalCenter
            }
            spacing: Theme.px(8)

            Btn {
                icon: "split"
                text: root.width > Theme.px(1200) ? "Split" : ""
                Accessible.name: "Show or hide the side pane"
                visible: Ui.view !== "settings"
                opacity: Prefs.split ? 1 : 0.6
                onClicked: Prefs.split = !Prefs.split
            }

            Btn {
                icon: "plus"
                text: "Create new"
                onClicked: Ui.create()
            }
        }
    }

    ViewLoader {
        anchors {
            left: top.left
            right: top.right
            top: top.bottom
            topMargin: Theme.px(16)
            bottom: parent.bottom
            bottomMargin: Theme.px(14)
        }
    }
}
