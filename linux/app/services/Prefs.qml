pragma Singleton

import QtQuick
import Quickshell
import Quickshell.Io

/// Settings about how this app looks. Those that change planning are in
/// Planner.settings, and are synced.
Singleton {
    id: root

    /// "sidebar" or "tiles"
    property alias layout: stored.layout
    property alias followDesktop: stored.followDesktop
    /// Used when not following the desktop.
    property alias dark: stored.dark
    /// In percent
    property alias opacity: stored.opacity
    property alias compact: stored.compact
    /// In pixels
    property alias textSize: stored.textSize
    property alias showTasks: stored.showTasks
    property alias showFreeTime: stored.showFreeTime
    /// Whether to show the pane beside the main one.
    property alias split: stored.split
    /// Whether the calendar shows a month instead of a week.
    property alias month: stored.month
    /// Where the last new event and task went. Used while they exist.
    property alias calendar: stored.calendar
    property alias list: stored.list

    readonly property string folder: (Quickshell.env("XDG_CONFIG_HOME") || Quickshell.env("HOME") + "/.config") + "/seiton"

    // Reading the text waits for the file. Otherwise the defaults would show
    // for a moment.
    Component.onCompleted: file.text()

    FileView {
        id: file

        path: root.folder + "/linux.json"
        blockLoading: true
        printErrors: false
        watchChanges: true
        onFileChanged: reload()
        onAdapterUpdated: writeAdapter()

        JsonAdapter {
            id: stored

            property string layout: "sidebar"
            property bool followDesktop: true
            property bool dark: true
            property int opacity: 90
            property bool compact: false
            property int textSize: 15
            property bool showTasks: true
            property bool showFreeTime: true
            property bool split: true
            property bool month: false
            property string calendar: ""
            property string list: ""
        }
    }
}
