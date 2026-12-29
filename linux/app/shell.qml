//@ pragma AppId seiton

import QtQuick
import Quickshell
import Quickshell.Io
import qs.services

ShellRoot {
    id: root

    /// Shows the window here, or closes it if it is already in front.
    function toggle() {
        if (Ui.open && window.item?.active)
            Ui.open = false;
        else
            show("");
    }

    function show(view) {
        if (view)
            Ui.go(view);
        // It may be on another workspace, so open it again on this one.
        if (Ui.open && !window.item?.active)
            Ui.open = false;
        Qt.callLater(() => Ui.open = true);
    }

    LazyLoader {
        id: window

        active: Ui.open

        MainWindow {}
    }

    LazyLoader {
        // The hidden compositor for screenshots can't show it over the window,
        // so in demo mode the window does.
        active: Ui.quickAdd && !Planner.demo

        QuickAddWindow {}
    }

    AppIcon {}

    IpcHandler {
        target: "seiton"

        function toggle(): void {
            root.toggle();
        }

        /// `view` is "agenda", "calendar", "tasks" or "settings".
        function open(view: string): void {
            root.show(["agenda", "calendar", "tasks", "settings"].includes(view) ? view : "agenda");
        }

        /// Opens the agenda of a day with one of its entries selected. `key`
        /// is the one that items.js gives it.
        function select(day: string, key: string): void {
            Ui.showDay(day);
            Ui.selected = key;
            root.show("agenda");
        }

        function quickAdd(): void {
            // From anywhere, so not about the day in the window.
            Ui.quickAddDay = "";
            Ui.quickAddText = "";
            Ui.quickAdd = !Ui.quickAdd;
        }

        /// Opens quick add with some text already in it.
        function quickAddText(text: string): void {
            Ui.quickAddDay = "";
            Ui.quickAddText = text;
            Ui.quickAdd = true;
        }
    }
}
