# Tech stack

Seiton is a day planner that combines calendars, tasks and mail. It targets Linux (Hyprland) first, then iPhone.

Status: December 2026. The shared core, `seitond` and the `seiton` command are implemented; everything else is planned. Library choices should be checked again when each part is started.

Design: [Day planner for iPhone and Linux](https://claude.ai/artifact/Jtn2MTL9rGAoXb4fYvaZKJ)

## Principles

- **No Seiton server.** Each device syncs directly with the user's calendar and mail providers.
- **Private by default.** Mail and photos are analyzed on the device.
- **One set of rules.** Planning, date parsing and sync live in a shared core, so every platform gives the same result.
- **Works offline.** Each device has its own local database.

## Overview

```text
              Calendar and mail providers
                (CalDAV, IMAP)
                 |            |
        +--------+            +--------+
        |                              |
  Linux |                       iPhone |
  +-----+----------------+    +--------+-------------+
  | seitond              |    | Expo app             |
  |   seiton-core (Rust) |    |   Swift module       |
  |   SQLite             |    |   seiton-core (Rust) |
  +-----+----------------+    |   SQLite             |
        | Unix socket         +--------+-------------+
  +-----+----------------+             | prepared data
  | Quickshell UI        |    +--------+-------------+
  | Bar popout           |    | Widgets              |
  | seiton CLI           |    +----------------------+
  +----------------------+
```

## Shared core: `seiton-core`

| Part | Choice |
|---|---|
| Language | Rust |
| Storage | SQLite through `rusqlite` |
| Search | SQLite FTS5 |
| Events and tasks | CalDAV, with `VEVENT` for events and `VTODO` for tasks |
| Mail | IMAP through `async-imap`, parsed with `mail-parser` |
| Dates and repeats | `jiff` and `rrule` |
| Swift bindings | UniFFI |

The core also contains the free-slot planner, the quick-add parser, mail suggestions and the timetable parser. Mail suggestions start with rules and date parsing; a local model is an option only if those fall short.

The core must not contain D-Bus, systemd, Hyprland or Apple code. Password storage, notifications, text recognition and background scheduling are interfaces that each platform implements.

## Linux

Hyprland is the only supported desktop.

| Part | Choice |
|---|---|
| Background service | `seitond`, a systemd user service |
| Interface | Quickshell and QML, in its own config separate from the bar |
| Communication | Unix socket between `seitond` and the interface, with [JSON lines](api.md) |
| Command line | `seiton`, for testing and shortcuts |
| Bar popout | Small module in the existing Quickshell bar |
| Quick add | Layer-shell overlay |
| Shortcuts | Bound in the Hyprland config |
| Theme | Shell colors, Hyprland gaps and corners, with built-in dark and light palettes as the fallback |
| Reminders | Desktop notifications. The notification service applies do not disturb. |
| Passwords | Secret Service |
| Text recognition | Tesseract, to be tested on real photos |

The Sidebar and Tiles layouts share the same data and controls.

## iPhone

Proposed, not yet confirmed. Expo is the recommendation because development happens on Linux, without a Mac.

| Part | Choice |
|---|---|
| Interface | Expo, React Native and TypeScript |
| Core access | Small Swift module around the UniFFI bindings |
| Widgets | `expo-widgets` for the Home and Lock Screen |
| Passwords | Keychain |
| Text recognition | Apple Vision, through a Swift module |
| App builds | Expo's cloud build service |
| Core builds | Hosted macOS runner |

This needs an iPhone for testing and a paid Apple developer account.

Two tests come before the full app:

1. One Expo screen that calls the Rust core.
2. One tappable widget that marks a task as done. If this fails, only the widgets are written in Swift.

## Alternatives considered

| Alternative | Why not |
|---|---|
| Standalone Qt app on Linux | Only needed for KDE and GNOME support |
| Flutter or Tauri everywhere | Shell integration and widgets would still be native work |
| SwiftUI for the whole iPhone app | Slow to develop without a Mac |
| xtool for building on Linux | App Intents tooling not yet supported on Linux, and Apple's license generally limits Xcode to Apple computers |

## Known limits and risks

- **Task sync depends on the provider.** Google's CalDAV doesn't support `VTODO`.
- **Gmail and Outlook need OAuth.** Outlook also has no CalDAV.
- **iPhone sync isn't instant.** iOS decides when background refresh runs, so the app also syncs when opened.
- **iPhone widgets can't call the Rust core directly.** The app prepares their data.
- **Timetable photos are the least certain feature.** Recognition quality needs testing early.

## Open decisions

- Which calendar and mail providers to support first
- Whether to confirm Expo for iPhone
- How iPhone gets the Linux colors; the simplest option is a one-time copy by QR code
- Whether "when to leave" may use an online routing service

## Build order

1. Rust core
2. `seitond`
3. Linux app
4. Calendar and task sync
5. Mail suggestions
6. Timetable photos
7. iPhone app

Android and macOS apps are possible later, but aren't planned now. Tasks are tracked in `kit`.
