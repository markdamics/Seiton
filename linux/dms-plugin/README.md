# Seiton for DankMaterialShell

Shows what is going on now in the bar, with the time left. The popout adds what comes next, and a button to finish the current task.

This is only the bar widget. The plan itself is kept by [Seiton](https://github.com/markdamics/Seiton), a day planner for Hyprland, which has to be installed first.

## Installing

1. Install Seiton as described in [its README](https://github.com/markdamics/Seiton#installing-on-linux). The widget needs the background service, `seitond`. "Open Seiton", "Create new", right click and clicking what comes next also need the app.
2. Install the plugin from **Settings > Plugins > Browse**, or with `dms plugins install seiton`.
3. Turn it on, and add Seiton to the bar.

It needs DankMaterialShell 2.0.0 or later.

## Use

| Action | What it does |
|---|---|
| Click | Opens the popout |
| Click something in the popout that comes next | Opens Seiton with it selected |
| Right click | Opens quick add |

If the bar says "Seiton is off", start the service with `systemctl --user start seitond`.

The widget only talks to `seitond`, over a socket on your computer. It makes no network connections.
