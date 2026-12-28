# Tech stack

Seiton is a day planner that combines calendars, tasks and mail. It targets Linux (Hyprland) first, then iPhone.

Status: December 2026. The shared core, including merging changes between devices, `seitond` and the `seiton` command are implemented; everything else is planned. Library choices should be checked again when each part is started.

Design: [Day planner for iPhone and Linux](https://claude.ai/artifact/Jtn2MTL9rGAoXb4fYvaZKJ)

## Principles

- **No cloud and no account.** The user's devices sync directly with each other. Calendar and mail providers are optional sources, never where Seiton keeps its data.
- **Every device has everything.** Any one device is enough to restore the others.
- **Private by default.** Mail and photos are analyzed on the device.
- **One set of rules.** Planning, date parsing and sync live in a shared core, so every platform gives the same result.
- **Works offline.** Each device has its own complete database, and syncs when it can reach another one.

## Overview

```text
  Linux                         iPhone
  +----------------------+    +----------------------+
  | seitond              |    | Expo app             |
  |   seiton-core (Rust) |    |   Swift module       |
  |   seiton-sync (Rust) |<-->|   seiton-core (Rust) |
  |   SQLite, all data   |sync|   seiton-sync (Rust) |
  +-----+----------------+    |   SQLite, all data   |
        | Unix socket         +--------+-------------+
  +-----+----------------+             | prepared data
  | Quickshell UI        |    +--------+-------------+
  | Bar popout           |    | Widgets              |
  | seiton CLI           |    +----------------------+
  +----------------------+

  Optional, on either device: mail (IMAP) and calendars (CalDAV)
```

## Shared core: `seiton-core`

| Part | Choice |
|---|---|
| Language | Rust |
| Storage | SQLite through `rusqlite` |
| Search | SQLite FTS5 |
| Merging changes from other devices | Own code, see [Device sync](#device-sync) |
| Calendar providers (optional) | CalDAV, with `VEVENT` for events |
| Mail | IMAP through `async-imap`, parsed with `mail-parser` |
| Dates and repeats | `jiff` and `rrule` |
| Swift bindings | UniFFI |

The core also contains the free-slot planner, the quick-add parser, mail suggestions and the timetable parser. Mail suggestions start with rules and date parsing; a local model is an option only if those fall short.

The core must not contain D-Bus, systemd, Hyprland or Apple code. Password storage, notifications, text recognition and background scheduling are interfaces that each platform implements.

## Device sync

Syncing only on the same network is confirmed for the first version; recording and merging changes is implemented in `seiton-core`. Pairing and the connection are proposed, and go in a new crate, `seiton-sync`.

### Pairing instead of login

There is no username or password. Each device makes its own key pair on first start, and devices trust each other's public keys.

1. The laptop shows a QR code with its public key, its addresses and a one-time secret that expires after five minutes.
2. The phone scans it and connects. The key in the code proves that it reached the right laptop, and the secret proves to the laptop that the phone saw the code.
3. Each side stores the other's key, and the phone copies everything.

After that, devices recognize each other without asking. A device without a camera takes the same code as text. Trusting one device means trusting those it has paired with, so a third device is scanned only once.

Private keys are kept in Secret Service on Linux and in the Keychain on iPhone. They are never synced. Face ID for opening the app is a possible extra and has nothing to do with syncing.

### Connection

| Part | Choice |
|---|---|
| Transport | `iroh`: encrypted QUIC connections, addressed by public key |
| Who connects | The phone, because iOS suspends apps in the background. `seitond` listens on a fixed UDP port. |
| Finding the laptop | Last known addresses first, then local discovery (mDNS). The iPhone app uses Apple's own Bonjour API. |
| When | When the app opens, after each change while connected, and when iOS allows a background refresh |
| Away from home | Not at first: changes wait until both devices are on the same network |

`iroh` is set up without its public relay and lookup servers, which are on in its usual preset. Syncing away from home can be added later without changing the rest:

| Option | Third party involved | Cost to the user |
|---|---|---|
| Same network only (first version) | None | Changes wait until both are home |
| WireGuard to the home router | None | Router setup and a reachable home address; the laptop must be on |
| Own `iroh` relay | A rented server, or none if it runs at home | A server to maintain |
| Public `iroh` relays | Yes. They can't read the data, but see IP addresses and connection times. | None |

### Merging

- Every change is stamped with the device and a hybrid logical clock, which keeps changes in order even if a device's clock is a little off.
- The latest change to each field wins. Renaming a task on the laptop and ticking it off on the phone keeps both. Two edits to the same notes keep only the later one.
- An event's start, time zone and length count as one field, because they only make sense together.
- Each step of a task and each cancelled occurrence of an event is merged on its own, so ticking or cancelling two different ones keeps both.
- Deleting leaves a small marker, so that another device doesn't bring the item back. If a list was deleted while another device added a task to it, the list returns with that task.
- Devices tell each other the last change they have seen from every device, and send only what is missing. A new device gets everything.

Tasks, steps, lists, events, calendars, planning settings, saved mail and the list of devices are synced. Search indexes are rebuilt on each device. Mail and calendar passwords aren't synced; they are entered on each device.

When two devices do the same thing before syncing, the new item gets the same id on both, so it isn't there twice. This covers the next task after finishing a repeating one, a moved occurrence, and saved mail.

An app that edits an item sends it as it was when it was opened and as the user left it, and only the difference is applied. A change that arrives from another device while an editor is open is kept.

Still to solve: each new device makes its own default list and calendar, so pairing would leave two of each. A device that is being paired must drop its unused ones.

### Losing a device

- **One device lost:** remove it on another one, then pair the replacement, which copies everything back. Removing stops future syncing but can't erase the lost device, so both need disk encryption and a screen lock.
- **Something deleted by mistake:** syncing copies the deletion too, so it isn't a backup. `seitond` makes a local copy of the database on each day that it runs, and keeps the latest 30. A copy has no device id, so it gets a new one when it is restored; otherwise changes could be missed. Restoring one is described in the [README](../README.md#restoring-a-backup).
- **All devices lost:** only a backup elsewhere helps. Seiton can export a passphrase-encrypted file, to keep for example on a USB drive.

Changes that haven't been synced yet are lost with the device, so the app shows when it last synced.

### Alternatives considered

| Alternative | Why not |
|---|---|
| Syncthing on the database file | Copies whole files, so simultaneous changes conflict and copying an open SQLite database can corrupt it |
| Own CalDAV server | Needs a machine that is always on, and doesn't cover planning data and settings well |
| iCloud or another cloud drive | A cloud service |
| Automerge or another CRDT library | Merges text more finely, but is a second storage format to maintain; the core's own record of changes is one more SQLite table |
| Plain TCP with TLS | Possible, but means writing the parts that `iroh` already has |

## Linux

Hyprland is the only supported desktop.

| Part | Choice |
|---|---|
| Background service | `seitond`, a systemd user service |
| Interface | Quickshell and QML, in its own config separate from the bar |
| Communication | Unix socket between `seitond` and the interface, with [JSON lines](api.md) |
| Command line | `seiton`, for testing and shortcuts |
| Bar popout | Plugin for DankMaterialShell, the existing Quickshell bar |
| Quick add | Layer-shell overlay |
| Shortcuts | Bound in the Hyprland config |
| Theme | Shell colors, Hyprland gaps and corners, with built-in dark and light palettes as the fallback |
| Reminders | Desktop notifications, with buttons to mark a task done or to snooze for 10 minutes. The notification service applies do not disturb. |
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

Three tests come before the full app:

1. One Expo screen that calls the Rust core.
2. One tappable widget that marks a task as done. If this fails, only the widgets are written in Swift.
3. Pairing with the laptop and syncing one task over Wi-Fi.

## Alternatives considered

| Alternative | Why not |
|---|---|
| Standalone Qt app on Linux | Only needed for KDE and GNOME support |
| Flutter or Tauri everywhere | Shell integration and widgets would still be native work |
| SwiftUI for the whole iPhone app | Slow to develop without a Mac |
| xtool for building on Linux | App Intents tooling not yet supported on Linux, and Apple's license generally limits Xcode to Apple computers |

## Known limits and risks

- **Both devices must be awake and reachable to sync.** With two devices, nothing passes changes on while the laptop sleeps.
- **Networks can block it.** Guest Wi-Fi often separates devices, and the laptop's firewall must allow the port.
- **iPhone asks for local network access.** Apple restricts general multicast behind an entitlement it has to approve. Looking for one declared Bonjour service appears not to need it; test this early.
- **`iroh` needs Rust 1.91.** The workspace currently declares 1.89.
- **A calendar connected on two devices could be imported twice.** Imported events need ids derived from the provider's own.
- **Gmail and Outlook need OAuth.** Outlook also has no CalDAV.
- **iPhone sync isn't instant.** iOS decides when background refresh runs, so the app also syncs when opened.
- **iPhone widgets can't call the Rust core directly.** The app prepares their data.
- **Timetable photos are the least certain feature.** Recognition quality needs testing early.

## Open decisions

- Which calendar and mail providers to support first
- Whether to confirm Expo for iPhone
- How iPhone gets the Linux colors; the simplest option is to send them through device sync
- Whether "when to leave" may use an online routing service

## Build order

1. Rust core
2. `seitond`
3. Change recording and merging in the core (done)
4. Linux app (done, except for what needs the steps below)
5. Device sync, tested between two `seitond` instances with separate databases
6. Mail suggestions
7. Timetable photos
8. iPhone app, starting with pairing and sync
9. Calendar providers, as an optional extra

Android and macOS apps are possible later, but aren't planned now. Tasks are tracked in `kit`.
