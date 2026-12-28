import QtQuick
import qs.components
import qs.services

/// To the previous and next days, and back.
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
        visible: Ui.day !== Planner.today
        text: "Today"
        onClicked: Ui.showDay(Planner.today)
    }
}
