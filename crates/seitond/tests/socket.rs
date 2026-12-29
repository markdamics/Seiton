//! Runs the real service, in folders of its own and without D-Bus.

use std::{
    io::{BufRead, BufReader, Write},
    os::unix::net::UnixStream,
    path::PathBuf,
    process::{Child, Command, Stdio},
    thread::sleep,
    time::{Duration, Instant},
};

use seiton_core::{Calendar, Task, TaskList};
use serde_json::{Value, json};
use tempfile::TempDir;

struct Service {
    process: Child,
    folder: TempDir,
}

impl Service {
    fn start() -> Self {
        Self::start_with(|_| {})
    }

    fn start_with(change: impl FnOnce(&mut Command)) -> Self {
        let folder = tempfile::tempdir().unwrap();
        let mut command = command(&folder);
        change(&mut command);
        let process = command.spawn().unwrap();
        let service = Self { process, folder };
        service.wait_for(|s| UnixStream::connect(s.socket()).is_ok());
        service
    }

    fn socket(&self) -> PathBuf {
        self.folder.path().join("seiton.sock")
    }

    fn wait_for(&self, done: impl Fn(&Self) -> bool) {
        let start = Instant::now();
        while !done(self) {
            assert!(start.elapsed() < Duration::from_secs(10), "timed out");
            sleep(Duration::from_millis(5));
        }
    }

    fn client(&self) -> Client {
        let stream = UnixStream::connect(self.socket()).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(10)))
            .unwrap();
        Client(BufReader::new(stream))
    }
}

impl Drop for Service {
    fn drop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
    }
}

fn command(folder: &TempDir) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_seitond"));
    for variable in ["XDG_RUNTIME_DIR", "XDG_DATA_HOME", "XDG_STATE_HOME"] {
        command.env(variable, folder.path());
    }
    command
        .env("DBUS_SESSION_BUS_ADDRESS", "unix:path=/nonexistent")
        .env_remove("NOTIFY_SOCKET")
        .env_remove("SEITON_DEMO")
        .stderr(Stdio::null());
    command
}

struct Client(BufReader<UnixStream>);

impl Client {
    fn send(&mut self, line: &str) {
        writeln!(self.0.get_mut(), "{line}").unwrap();
    }

    fn receive(&mut self) -> Value {
        let mut line = String::new();
        self.0.read_line(&mut line).unwrap();
        serde_json::from_str(&line).unwrap()
    }

    fn call(&mut self, method: &str, params: Value) -> Value {
        self.send(&json!({"id": 1, "method": method, "params": params}).to_string());
        let reply = self.receive();
        assert_eq!(reply["id"], 1, "{reply}");
        assert!(reply.get("error").is_none(), "{reply}");
        reply["result"].clone()
    }
}

#[test]
fn a_task_from_quick_add_to_done() {
    let service = Service::start();
    let mut client = service.client();
    let added = client.call(
        "quick_add_task",
        json!({"text": "Call the bank tomorrow 14:00 for 20 min"}),
    );
    let task: Task = serde_json::from_value(added).unwrap();
    assert_eq!(task.title, "Call the bank");
    assert_eq!(task.minutes, Some(20));

    let tz = jiff::tz::TimeZone::system();
    let day = tz.to_datetime(task.planned_at.unwrap()).date();
    let agenda = client.call("agenda", json!({"from": day, "days": 1}));
    assert_eq!(agenda["tasks"][0]["title"], "Call the bank");
    let next_day = day.tomorrow().unwrap();
    let agenda = client.call("agenda", json!({"from": next_day, "days": 1}));
    assert_eq!(agenda, json!({"occurrences": [], "tasks": []}));

    client.call("complete_task", json!({"id": task.id}));
    assert_eq!(client.call("open_tasks", Value::Null), json!([]));
}

#[test]
fn two_editors_dont_overwrite_each_other() {
    let service = Service::start();
    let (mut one, mut two) = (service.client(), service.client());
    let before = one.call("quick_add_task", json!({"text": "Groceries"}));
    let edit = |field: &str, value: &str| {
        let mut after = before.clone();
        after[field] = json!(value);
        json!({"before": before, "after": after})
    };
    one.call("update_task", edit("title", "Shopping"));
    let updated = two.call("update_task", edit("notes", "Milk"));
    assert_eq!(updated["title"], "Shopping");
    assert_eq!(updated["notes"], "Milk");
    assert_eq!(one.call("open_tasks", Value::Null), json!([updated]));
}

#[test]
fn an_event_goes_to_the_oldest_calendar() {
    let service = Service::start();
    let mut client = service.client();
    // Sorts before the first one, which must not make it the default.
    client.call("save_calendar", json!(Calendar::new("A", "#000000")));
    let calendars = client.call("calendars", Value::Null);
    assert_eq!(calendars[1]["name"], "Personal");
    let event = client.call("quick_add_event", json!({"text": "Dentist fri 9:00"}));
    assert_eq!(event["calendar_id"], calendars[1]["id"]);

    // What the agenda returns can be sent back to cancel it.
    let day = &event["time"]["start"].as_str().unwrap()[..10];
    let agenda = client.call("agenda", json!({"from": day, "days": 1}));
    client.call("cancel_occurrence", agenda["occurrences"][0].clone());
    let agenda = client.call("agenda", json!({"from": day, "days": 1}));
    assert_eq!(agenda["occurrences"], json!([]));
}

#[test]
fn only_subscribers_hear_about_changes() {
    let service = Service::start();
    let (mut watcher, mut other) = (service.client(), service.client());
    watcher.call("subscribe", Value::Null);
    let list = TaskList::new("Home");
    other.call("save_list", json!(list));
    other.call("lists", Value::Null);
    other.call("delete_list", json!({"id": list.id}));
    assert_eq!(watcher.receive(), json!({"changed": ["lists"]}));
    assert_eq!(watcher.receive(), json!({"changed": ["lists", "tasks"]}));
}

#[test]
fn mistakes_get_an_error_and_keep_the_connection() {
    let service = Service::start();
    let mut client = service.client();
    for (line, id) in [
        ("not json", Value::Null),
        ("[1]", Value::Null),
        (r#"{"id": "a", "method": "fly"}"#, json!("a")),
        (r#"{"id": 2, "method": "task"}"#, json!(2)),
        (
            r#"{"id": 3, "method": "quick_add_task", "params": {"text": " "}}"#,
            json!(3),
        ),
    ] {
        client.send(line);
        let reply = client.receive();
        assert_eq!(reply["id"], id, "{reply}");
        assert!(reply["error"].is_string(), "{reply}");
    }
    assert_eq!(
        client.call("version", Value::Null),
        env!("CARGO_PKG_VERSION")
    );
}

#[test]
fn a_client_that_stops_reading_does_not_block_others() {
    let service = Service::start();
    let (mut stuck, mut other) = (service.client(), service.client());
    stuck.call("subscribe", Value::Null);
    let mut list = TaskList::new("Home");
    // More than fits into the socket and the queue together.
    for number in 0..2_000 {
        list.name = number.to_string();
        other.send(&json!({"id": 1, "method": "save_list", "params": list}).to_string());
        other.receive();
    }
    let mut rest = String::new();
    while stuck.0.read_line(&mut rest).unwrap() > 0 {
        rest.clear();
    }
}

#[test]
fn a_second_service_refuses_to_start() {
    let service = Service::start();
    let status = command(&service.folder).status().unwrap();
    assert!(!status.success());
    service.client().call("version", Value::Null);
}

#[test]
fn stops_cleanly_and_recovers_from_a_crash() {
    let mut service = Service::start();
    service
        .client()
        .call("quick_add_task", json!({"text": "Groceries"}));
    service.process.kill().unwrap();
    service.process.wait().unwrap();
    assert!(service.socket().exists());

    service.process = command(&service.folder).spawn().unwrap();
    service.wait_for(|s| UnixStream::connect(s.socket()).is_ok());
    let tasks = service.client().call("open_tasks", Value::Null);
    assert_eq!(tasks[0]["title"], "Groceries");

    let pid = service.process.id().to_string();
    assert!(Command::new("kill").arg(pid).status().unwrap().success());
    assert!(service.process.wait().unwrap().success());
    assert!(!service.socket().exists());
}

#[test]
fn a_draft_is_only_saved_by_the_client() {
    let service = Service::start();
    let mut client = service.client();
    let day = "2099-12-31";
    let draft = client.call("draft_task", json!({"text": "Gym 14:00", "day": day}));
    assert_eq!(client.call("open_tasks", Value::Null), json!([]));
    // Sending it twice, as after a lost reply, doesn't add it twice.
    client.call("save_task", draft.clone());
    client.call("save_task", draft.clone());
    let tasks = client.call("open_tasks", Value::Null);
    assert_eq!(tasks.as_array().unwrap().len(), 1);
    assert_eq!(tasks[0]["id"], draft["id"]);
    let agenda = client.call("agenda", json!({"from": day, "days": 1}));
    assert_eq!(agenda["tasks"], tasks);

    let event = client.call("draft_event", json!({"text": "Lunch 12:00", "day": day}));
    let agenda = client.call("agenda", json!({"from": day, "days": 1}));
    assert_eq!(agenda["occurrences"], json!([]));
    client.call("save_event", event.clone());
    let found = client.call("next_occurrence", json!({"id": event["id"]}));
    assert_eq!(found["time"], event["time"]);
}

#[test]
fn mistakes_can_be_undone() {
    let service = Service::start();
    let mut client = service.client();
    client.call("quick_add_task", json!({"text": "Gym every day 8:00"}));
    // As stored, in whole seconds.
    let before = client.call("open_tasks", Value::Null)[0].clone();
    let next = client.call("complete_task", json!({"id": before["id"]}));
    let undone = client.call("undo_complete", json!({"before": before, "next": next}));
    assert_eq!(undone, true);
    assert_eq!(client.call("open_tasks", Value::Null), json!([before]));

    let deleted = client.call("delete_list", json!({"id": before["list_id"]}));
    assert_eq!(client.call("open_tasks", Value::Null), json!([]));
    client.call("restore_list", deleted);
    assert_eq!(client.call("open_tasks", Value::Null), json!([before]));
}

#[test]
fn makes_a_backup_when_it_starts() {
    let service = Service::start();
    let folder = service.folder.path().join("seiton/backups");
    service.wait_for(|_| {
        std::fs::read_dir(&folder).is_ok_and(|mut files| {
            files.any(|f| {
                f.unwrap()
                    .file_name()
                    .to_string_lossy()
                    .starts_with("seiton-")
            })
        })
    });
}

#[test]
fn demo_mode_has_a_plan_and_keeps_nothing() {
    let service = Service::start_with(|command| {
        command.env("SEITON_DEMO", "2027-01-13T10:50");
    });
    let mut client = service.client();
    let agenda = client.call("agenda", json!({"from": "2027-01-13", "days": 1}));
    assert!(!agenda["occurrences"].as_array().unwrap().is_empty());
    assert!(!agenda["tasks"].as_array().unwrap().is_empty());

    // Its clock stands still.
    let task = client.call("draft_task", json!({"text": "Gym tomorrow 14:00"}));
    let tz = jiff::tz::TimeZone::system();
    let task: Task = serde_json::from_value(task).unwrap();
    let planned = tz.to_datetime(task.planned_at.unwrap());
    assert_eq!(planned.to_string(), "2027-01-14T14:00:00");

    client.send(r#"{"id": 1, "method": "has_password", "params": {"account": "a"}}"#);
    assert!(client.receive()["error"].is_string());
    assert!(!service.folder.path().join("seiton").exists());
}
