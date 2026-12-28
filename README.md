# Seiton

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/logo/seiton-logo-dark-background.svg">
  <img src="docs/logo/seiton-logo-light-background.svg" alt="Seiton" width="308">
</picture>

A day planner that combines calendars, tasks and mail, for Linux (Hyprland) first and then iPhone. See [the tech stack](docs/tech-stack.md) for the plan.

## Layout

| Folder | What it is |
|---|---|
| `crates/seiton-core` | Data model, storage, planner, quick add, repeats and search. No platform code. |
| `crates/seiton-api` | Messages between `seitond` and its clients, and a client for Rust. See [the socket API](docs/api.md). |
| `crates/seitond` | Background service for Linux: keeps the database, answers clients and shows reminders. |
| `crates/seiton-cli` | The `seiton` command. |
| `linux/app` | The Linux app: a Quickshell config with the window and the quick add overlay. |
| `linux/dms-plugin` | Plugin for the DankMaterialShell bar: what is going on now, and what comes next. |
| `linux/desktop` | The icon and the entry for app launchers. Reminders use the icon too. Once installed, the app keeps it in the colors of the theme. |
| `linux/tests` | Tests of the app's own logic. |
| `systemd` | The user services that run `seitond` and the app. |

## Installing on Linux

```sh
cargo install --locked --path crates/seitond
cargo install --locked --path crates/seiton-cli
install -Dm644 -t ~/.config/systemd/user systemd/seitond.service
systemctl --user daemon-reload
systemctl --user enable --now seitond
```

This needs Hyprland, a recent [Quickshell](https://quickshell.org) and the JetBrains Mono font for the app:

```sh
mkdir -p ~/.config/quickshell
ln -s "$PWD/linux/app" ~/.config/quickshell/seiton
install -Dm644 -t ~/.config/systemd/user systemd/seiton-app.service
systemctl --user daemon-reload
systemctl --user enable --now seiton-app
install -Dm644 -t ~/.local/share/icons/hicolor/scalable/apps linux/desktop/seiton.svg
install -Dm644 -t ~/.local/share/applications linux/desktop/seiton.desktop
```

And two shortcuts, in `~/.config/hypr/hyprland.lua`:

```lua
hl.bind("SUPER + A", hl.dsp.exec_cmd("qs -c seiton ipc call seiton quickAdd"))
hl.bind("SUPER + SHIFT + P", hl.dsp.exec_cmd("qs -c seiton ipc call seiton toggle"))
```

For the bar, link [the plugin](linux/dms-plugin/README.md), and then scan for plugins, turn on Seiton and add it to the bar in DankMaterialShell's settings:

```sh
ln -s "$PWD/linux/dms-plugin" ~/.config/dms/plugins/seiton
```

The app and the plugin are links, so keep this folder where it is.

Then try `seiton add Call the bank tomorrow 14:00 for 20 min` and `seiton agenda tomorrow`.

After an update, run the two `cargo install` lines again and then `systemctl --user restart seitond seiton-app`.

### Restoring a backup

`seitond` copies the database to `~/.local/share/seiton/backups` once a day and keeps the latest 30 copies. To go back to one, which loses every change made since then:

```sh
systemctl --user stop seitond
cd ~/.local/share/seiton
mkdir before-restoring
mv seiton.db* before-restoring/
cp backups/seiton-2026-12-28.db seiton.db
systemctl --user start seitond
```

They are on the same disk, so they don't help when that is lost.

## Development

```sh
cargo test
cargo clippy --all-targets
qmltestrunner6 -input linux/tests -platform offscreen
```

One test is skipped by default because it writes to your real keyring, and removes what it wrote:

```sh
cargo test -p seitond -- --ignored
```
