import QtQuick
import qs.components
import qs.services

/// To other days, and back.
Row {
    visible: Ui.view === "agenda" || Ui.view === "calendar"
    spacing: Theme.px(6)

    Btn {
        flat: true
        icon: "left"
        Accessible.name: "Earlier"
        onClicked: Ui.step(-1)
    }

    Btn {
        flat: true
        icon: "right"
        Accessible.name: "Later"
        onClicked: Ui.step(1)
    }

    Btn {
        flat: true
        icon: "calendar"
        Accessible.name: "Go to a day"
        onClicked: popup.opened ? popup.close() : popup.openAt(Ui.day)

        DayPopup {
            id: popup

            onChosen: day => Ui.showDay(day)
        }

        Connections {
            target: Ui
            function onChooseDay() {
                popup.openAt(Ui.day);
            }
        }
    }

    Btn {
        visible: Ui.view === "calendar"
        text: "Month"
        on: Prefs.month
        onClicked: Prefs.month = !Prefs.month
    }

    Btn {
        visible: Ui.day !== Planner.today
        text: "Today"
        onClicked: Ui.showDay(Planner.today)
    }
}
