# Seiton

A day planner that combines calendars, tasks and mail, for Linux (Hyprland) first and then iPhone. See [the tech stack](docs/tech-stack.md) for the plan.

## Layout

| Folder | What it is |
|---|---|
| `crates/seiton-core` | Data model, storage, planner, quick add, repeats and search. No platform code. |
| `crates/seiton-api` | Messages between `seitond` and its clients, and a client for Rust. See [the socket API](docs/api.md). |
| `crates/seitond` | Background service for Linux: keeps the database, answers clients and shows reminders. |
| `crates/seiton-cli` | The `seiton` command. |
| `systemd` | The user service that runs `seitond`. |

## Installing on Linux

```sh
cargo install --locked --path crates/seitond
cargo install --locked --path crates/seiton-cli
install -Dm644 -t ~/.config/systemd/user systemd/seitond.service
systemctl --user daemon-reload
systemctl --user enable --now seitond
```

Then try `seiton add Call the bank tomorrow 14:00 for 20 min` and `seiton agenda tomorrow`.

After an update, run the two `cargo install` lines again and then `systemctl --user restart seitond`.

## Development

```sh
cargo test
cargo clippy --all-targets
```

One test is skipped by default because it writes to your real keyring, and removes what it wrote:

```sh
cargo test -p seitond -- --ignored
```
