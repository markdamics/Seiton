pragma Singleton

import QtQuick
import Quickshell
import Quickshell.Hyprland
import Quickshell.Io

/// Colors from DankMaterialShell, and gaps and corners from Hyprland. Without
/// them, or if the user prefers, the palettes of the design.
Singleton {
    id: root

    property var shell: null
    readonly property bool useShell: Prefs.followDesktop && shell !== null
    readonly property bool dark: useShell ? shell.mode !== "light" : Prefs.dark

    readonly property var palette: useShell ? fromShell(shell.colors[dark ? "dark" : "light"]) : dark ? night : day

    readonly property color background: palette.background
    /// Behind panels, and behind things that float above them.
    readonly property color panel: palette.panel
    readonly property color popup: palette.popup
    readonly property color text: palette.text
    readonly property color subtext: palette.subtext
    readonly property color faint: palette.faint
    readonly property color accent: palette.accent
    readonly property color accentText: palette.accentText
    readonly property color selected: palette.selected
    readonly property color border: palette.border
    /// Between the rows of a panel.
    readonly property color line: palette.line
    /// The empty part of a bar.
    readonly property color track: palette.track
    readonly property color error: palette.error

    readonly property var night: ({
            background: "#080b12", panel: Qt.rgba(0.043, 0.059, 0.094, 0.6), popup: "#0b0f18", text: "#dfe3ec",
            subtext: "#a6aebd", faint: "#8f98a8", accent: "#b3c7ed", accentText: "#1c2c45", selected: "#2e3849",
            border: "#232c3c", line: "#161e2b", track: "#181f2c", error: "#f0a8a0"
        })
    readonly property var day: ({
            background: "#eef1f7", panel: Qt.rgba(1, 1, 1, 0.75), popup: "#f8f9fc", text: "#1a2130",
            subtext: "#4c5668", faint: "#5d6779", accent: "#3d5f94", accentText: "#ffffff", selected: "#d5e0f5",
            border: "#c9d1de", line: "#e0e5ee", track: "#dbe2ee", error: "#a3342a"
        })

    /// The parts of the logo, and of the app's icon.
    readonly property var logo: ({
            upper: accent, lower: mix(accent, background, dark ? 0.5 : 0.6), middle: text, name: text
        })
    readonly property var icon: dark ? {
        background: popup, upper: accent, lower: logo.lower, middle: text
    } : {
        background: accent, upper: accentText, lower: mix(accentText, accent, 0.5), middle: accentText
    }

    function alpha(color, amount) {
        const c = Qt.color(color);
        return Qt.rgba(c.r, c.g, c.b, amount);
    }

    /// `amount` of `a`, and the rest of `b`.
    function mix(a, b, amount) {
        a = Qt.color(a);
        b = Qt.color(b);
        const part = name => a[name] * amount + b[name] * (1 - amount);
        return Qt.rgba(part("r"), part("g"), part("b"), 1);
    }

    function fromShell(c) {
        return {
            background: c.surface,
            panel: alpha(root.dark ? c.surface_container_low : c.surface_container_lowest, 0.75),
            popup: root.dark ? c.surface_container_low : c.surface_container_lowest,
            text: c.on_surface,
            subtext: c.on_surface_variant,
            // The shell's outline is too weak for text.
            faint: mix(c.on_surface_variant, c.outline, 0.6),
            accent: c.primary,
            accentText: c.on_primary,
            selected: c.secondary_container,
            border: mix(c.outline_variant, c.surface, 0.7),
            line: mix(c.outline_variant, c.surface, 0.35),
            track: c.surface_container_highest,
            error: c.error
        };
    }

    /// The user's calendar color, as text that is readable on this background.
    function calendarText(color) {
        if (!color)
            return accent;
        const c = Qt.color(color);
        // Gray has no hue.
        return Qt.hsla(Math.max(0, c.hslHue), Math.min(c.hslSaturation, 0.7), dark ? 0.78 : 0.31, 1);
    }

    function calendarFill(color) {
        return mix(calendarText(color), background, dark ? 0.14 : 0.13);
    }

    function calendarBorder(color) {
        return mix(calendarText(color), background, 0.38);
    }

    // Sizes. The design is drawn for text of 15 pixels.

    readonly property string font: "JetBrains Mono"

    function px(size) {
        return Math.round(size * Prefs.textSize / 15);
    }

    readonly property int row: px(Prefs.compact ? 52 : 66)
    readonly property int control: px(Prefs.compact ? 36 : 42)

    property int hyprRounding: 4
    property int hyprGap: 4

    /// Of panels. Things inside them are a little sharper.
    readonly property int radius: Prefs.followDesktop ? Math.min(hyprRounding + 1, 16) : 6
    readonly property int innerRadius: Math.max(0, radius - 1)
    readonly property int gap: Prefs.followDesktop ? Math.min(Math.max(hyprGap * 2, 6), 24) : 10

    Component.onCompleted: colors.text()

    FileView {
        id: colors

        path: (Quickshell.env("XDG_CACHE_HOME") || Quickshell.env("HOME") + "/.cache") + "/dms/dms-colors.json"
        blockLoading: true
        printErrors: false
        watchChanges: true
        onFileChanged: reload()
        onLoadFailed: root.shell = null
        onTextChanged: {
            try {
                const read = JSON.parse(text());
                // The file is written in place, so it can be seen half done.
                if (read.colors?.light?.primary && read.colors?.dark?.primary)
                    root.shell = read;
            } catch (error) {}
        }
    }

    Connections {
        target: Hyprland
        function onRawEvent(event) {
            if (event.name === "configreloaded")
                hyprctl.running = true;
        }
    }

    Process {
        id: hyprctl

        running: Quickshell.env("HYPRLAND_INSTANCE_SIGNATURE") !== null
        command: ["sh", "-c", "hyprctl -j getoption decoration:rounding; hyprctl -j getoption general:gaps_in"]
        stdout: StdioCollector {
            onStreamFinished: {
                const rounding = /"int":\s*(\d+)/.exec(text), gap = /"css":\s*"(\d+)/.exec(text);
                if (rounding)
                    root.hyprRounding = Number(rounding[1]);
                if (gap)
                    root.hyprGap = Number(gap[1]);
            }
        }
    }
}
