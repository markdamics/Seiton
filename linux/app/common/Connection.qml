import QtQuick
import Quickshell
import Quickshell.Io

/// A connection to seitond that comes back by itself. See docs/api.md.
Item {
    id: root

    /// Whether requests can be made.
    readonly property bool ready: socket.connected

    /// After connecting, and again whenever some of what is stored changed.
    /// The names are those of the API, such as "tasks".
    signal changed(var names)
    /// A request without its own handler for errors failed.
    signal failed(string message)

    property int lastId: 0
    property var waiting: ({})

    /// `done` gets the result. Without `onError`, errors go to `failed`.
    function call(method, params, done, onError) {
        if (!socket.connected) {
            (onError || failed)("Seiton's background service isn't running");
            return;
        }
        const id = ++lastId;
        waiting[id] = { done, onError };
        const request = { id, method };
        if (params !== null && params !== undefined)
            request.params = params;
        socket.write(JSON.stringify(request) + "\n");
        socket.flush();
    }

    function receive(line) {
        const message = JSON.parse(line);
        if (message.changed) {
            changed(message.changed);
            return;
        }
        const request = waiting[message.id];
        delete waiting[message.id];
        if (message.error !== undefined)
            (request?.onError || failed)(message.error);
        else if (request?.done)
            request.done(message.result);
    }

    Socket {
        id: socket

        path: Quickshell.env("XDG_RUNTIME_DIR") + "/seiton.sock"
        connected: true
        parser: SplitParser {
            onRead: line => root.receive(line)
        }
        onConnectionStateChanged: {
            if (connected) {
                root.call("subscribe");
                root.changed(["tasks", "events", "lists", "calendars", "settings"]);
            } else {
                const lost = Object.values(root.waiting);
                root.waiting = {};
                for (const request of lost)
                    (request.onError || root.failed)("Lost the connection to Seiton's background service");
            }
        }
    }

    Timer {
        interval: 2000
        repeat: true
        running: !socket.connected
        onTriggered: socket.connected = true
    }
}
