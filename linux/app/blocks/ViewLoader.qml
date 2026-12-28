import QtQuick
import qs.services
import qs.views

Loader {
    sourceComponent: ({
            agenda,
            calendar,
            tasks,
            search,
            settings
        })[Ui.view]

    Component {
        id: agenda

        Agenda {}
    }

    Component {
        id: calendar

        Calendar {}
    }

    Component {
        id: tasks

        Tasks {}
    }

    Component {
        id: search

        Search {}
    }

    Component {
        id: settings

        Settings {}
    }
}
