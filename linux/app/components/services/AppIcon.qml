import QtQuick
import Quickshell
import Quickshell.Io
import "../common/logo.js" as Logo

/// Keeps the installed icon, which launchers and reminders show, in the
/// theme's colors. Does nothing if it isn't installed.
Scope {
    id: root

    readonly property string wanted: Logo.icon(Theme.icon)

    onWantedChanged: wait.restart()

    function update() {
        if (file.loaded && file.text() !== wanted)
            file.setText(wanted);
    }

    // The colors change one after another.
    Timer {
        id: wait

        interval: 300
        onTriggered: root.update()
    }

    FileView {
        id: file

        path: (Quickshell.env("XDG_DATA_HOME") || Quickshell.env("HOME") + "/.local/share") + "/icons/hicolor/scalable/apps/seiton.svg"
        printErrors: false
        onLoaded: wait.restart()
    }
}
