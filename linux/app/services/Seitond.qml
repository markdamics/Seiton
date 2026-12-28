pragma Singleton

import QtQuick
import Quickshell
import qs.common

/// The app's one connection to seitond.
Singleton {
    id: root

    readonly property alias ready: connection.ready

    signal changed(var names)

    function call(method, params, done, onError) {
        connection.call(method, params, done, onError);
    }

    Connection {
        id: connection

        onChanged: names => root.changed(names)
        onFailed: message => Ui.say(message)
    }
}
