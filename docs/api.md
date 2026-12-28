# Socket API

`seitond` listens on `$XDG_RUNTIME_DIR/seiton.sock`. Every message, in both directions, is one line of JSON.

The full list of requests and their results is in [`crates/seiton-api/src/lib.rs`](../crates/seiton-api/src/lib.rs). The items in them, such as tasks and events, are the types in [`crates/seiton-core/src/model.rs`](../crates/seiton-core/src/model.rs).

## Requests

```json
{"id": 1, "method": "agenda", "params": {"from": "2026-12-28", "days": 1}}
```

- `id` can be any JSON value. The reply has the same one.
- `method` is the name of the request in `snake_case`.
- `params` is left out for requests that take none. Requests that save an item take the item itself, such as a whole task for `save_task`.

The reply has either a `result` or an `error`, which is text to show to the user. An error doesn't close the connection.

```json
{"id": 1, "result": {"occurrences": [], "tasks": []}}
{"id": 1, "error": "no task with id 019b…"}
```

## Editing

An item can change while the user is editing it, for example because another device was synced. To keep both changes, send an edit with the item as it was when it was opened and as the user left it:

```json
{"id": 2, "method": "update_task", "params": {"before": {"title": "Groceries", …}, "after": {"title": "Shopping", …}}}
```

Both are whole items. Only what differs between them is changed, and the result is the item as it is stored now. The same goes for `update_event`, `update_calendar` and `update_settings`.

If the item was deleted in the meantime, the reply is an error. Sending it with `save_task` or `save_event` brings it back, so ask the user first.

The `save_…` requests replace the whole item. Use them for new items, and for one moved occurrence of a repeating event.

## Changes

After a `subscribe` request, the client also gets a message whenever something changes, including through its own requests:

```json
{"changed": ["lists", "tasks"]}
```

The names are `tasks`, `events`, `lists`, `calendars` and `settings`. The message doesn't say what the change was, so ask again for whatever is on screen.

A client that stops reading is disconnected. After connecting again, it should ask for everything again, because it may have missed changes.

## Trying it out

```sh
seiton watch
seiton call open_tasks
seiton call agenda '{"from": "2026-12-28", "days": 7}'
```
