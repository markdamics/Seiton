import QtQuick
import qs.Common

/// Keeps the plugin off, and says why, when Seiton itself isn't installed. The
/// service may be installed but not running: the widget shows that by itself.
QtObject {
    function check(done) {
        // DMS may not have Cargo's folder in its PATH.
        const command = "command -v seitond || test -x \"${CARGO_HOME:-$HOME/.cargo}/bin/seitond\"";
        Proc.runCommand("seiton.startupCheck", ["sh", "-c", command], (output, exitCode) => {
            done(exitCode === 0 ? null : {
                title: "Seiton isn't installed",
                details: "This plugin shows the plan kept by Seiton's background service, seitond. Install it as described at https://github.com/markdamics/Seiton and then turn the plugin on again."
            });
        });
    }
}
