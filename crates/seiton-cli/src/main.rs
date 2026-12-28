//! `seiton`: talks to `seitond` from a terminal, script or keyboard shortcut.

mod show;

use std::{
    error::Error,
    io::{self, IsTerminal},
    process::ExitCode,
};

use clap::{Parser, Subcommand};
use jiff::{SignedDuration, Timestamp, ZonedDateTime, civil::Date, tz::TimeZone};
use seiton_api::{Agenda, Client, Request};
use seiton_core::{
    Calendar, Event, Interval, QuickAdd, SearchHit, SearchKind, Settings, Task, TaskId, TaskList,
};
use serde_json::{Value, json};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

/// Day planner. Needs the seitond service to be running.
#[derive(Parser)]
#[command(version)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Add a task or event, such as: seiton add Call the bank tomorrow 14:00 for 20 min
    Add {
        #[arg(required = true)]
        text: Vec<String>,
        /// Add an event instead of a task
        #[arg(short, long)]
        event: bool,
        /// The list for the task
        #[arg(short, long, conflicts_with = "event")]
        list: Option<String>,
        /// The calendar for the event
        #[arg(short, long, requires = "event")]
        calendar: Option<String>,
        /// Only show how the text is understood
        #[arg(short = 'n', long)]
        dry_run: bool,
    },
    /// Show what is planned
    Agenda {
        /// Such as 2026-12-28, tomorrow or fri
        #[arg(default_value = "today")]
        day: String,
        #[arg(short, long, default_value_t = 1)]
        days: u16,
    },
    /// Show the free time of a day
    Free {
        #[arg(default_value = "today")]
        day: String,
    },
    /// Show the open tasks
    Tasks {
        /// Show those done in the last 30 days instead
        #[arg(long)]
        done: bool,
    },
    /// Mark a task as done. IDs can be shortened to their ending.
    Done { id: String },
    /// Mark a task as not done
    Reopen { id: String },
    /// Plan a task in the first free time
    Plan { id: String },
    /// Delete a task
    Delete { id: String },
    /// Search tasks, events and mail
    Search {
        #[arg(required = true)]
        text: Vec<String>,
    },
    /// Manage account passwords in the keyring
    Password {
        #[command(subcommand)]
        command: PasswordCommand,
    },
    /// Print a line of JSON whenever something changes
    Watch,
    /// Send any request, such as: seiton call task '{"id": "…"}'
    Call {
        method: String,
        /// As JSON
        params: Option<String>,
    },
}

#[derive(Subcommand)]
enum PasswordCommand {
    /// Store a password. It is asked for, or read from standard input.
    Set {
        account: String,
    },
    /// Say whether there is a password
    Check {
        account: String,
    },
    Delete {
        account: String,
    },
}

fn main() -> ExitCode {
    match run(Cli::parse().command) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("seiton: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run(command: Command) -> Result<()> {
    let mut client = Client::connect()
        .map_err(|error| format!("can't reach seitond, is it running? ({error})"))?;
    let tz = TimeZone::system();
    match command {
        Command::Add {
            text,
            event,
            list,
            calendar,
            dry_run,
        } => {
            let text = text.join(" ");
            if dry_run {
                let parsed: QuickAdd = client.call(&Request::ParseQuickAdd { text, day: None })?;
                println!("{}", serde_json::to_string_pretty(&parsed)?);
            } else if event {
                let calendars: Vec<Calendar> = client.call(&Request::Calendars)?;
                let names = calendars.iter().map(|c| (c.id, &*c.name));
                let calendar_id = calendar.map(|name| by_name(&name, names)).transpose()?;
                let event: Event = client.call(&Request::QuickAddEvent { text, calendar_id })?;
                println!(
                    "{}",
                    show::event(&event.title, &event.location, &event.time)
                );
            } else {
                let lists: Vec<TaskList> = client.call(&Request::Lists)?;
                let names = lists.iter().map(|l| (l.id, &*l.name));
                let list_id = list.map(|name| by_name(&name, names)).transpose()?;
                let task: Task = client.call(&Request::QuickAddTask { text, list_id })?;
                println!("{}", show::task(&task, &tz));
            }
        }
        Command::Agenda { day, days } => {
            let from = parse_day(&day)?;
            let agenda: Agenda = client.call(&Request::Agenda { from, days })?;
            let settings: Settings = client.call(&Request::Settings)?;
            print!("{}", show::agenda(&agenda, &settings, &tz)?);
        }
        Command::Free { day } => {
            let day = parse_day(&day)?;
            let free: Vec<Interval> = client.call(&Request::FreeTime { day })?;
            for interval in free {
                println!("{}", show::times(&interval, &tz));
            }
        }
        Command::Tasks { done } => {
            let tasks = if done {
                done_tasks(&mut client)?
            } else {
                client.call(&Request::OpenTasks)?
            };
            for task in tasks {
                println!("{}", show::task(&task, &tz));
            }
        }
        Command::Done { id } => {
            let id = open_task(&mut client, &id)?;
            let next: Option<Task> = client.call(&Request::CompleteTask { id })?;
            if let Some(next) = next {
                println!("Next: {}", show::task(&next, &tz));
            }
        }
        Command::Reopen { id } => {
            let id = by_ending(&id, &done_tasks(&mut client)?)?;
            client.call::<()>(&Request::ReopenTask { id })?;
        }
        Command::Plan { id } => {
            let id = open_task(&mut client, &id)?;
            let start: Option<Timestamp> = client.call(&Request::PlanTask { id })?;
            let start = start.ok_or("nothing is free in the next 30 days")?;
            println!("{}", show::day_and_time(start, &tz));
        }
        Command::Delete { id } => {
            let id = open_task(&mut client, &id)?;
            client.call::<()>(&Request::DeleteTask { id })?;
        }
        Command::Search { text } => {
            for kind in [SearchKind::Task, SearchKind::Event, SearchKind::Mail] {
                let text = text.join(" ");
                let limit = 20;
                let hits: Vec<SearchHit> = client.call(&Request::Search { kind, text, limit })?;
                for hit in hits {
                    println!("{}", show::hit(&hit));
                }
            }
        }
        Command::Password { command } => password(&mut client, command)?,
        Command::Watch => {
            client.call::<()>(&Request::Subscribe)?;
            loop {
                println!("{}", serde_json::to_string(&client.next_change()?)?);
            }
        }
        Command::Call { method, params } => {
            let mut request = json!({ "method": method });
            if let Some(params) = params {
                request["params"] = serde_json::from_str(&params)?;
            }
            let result: Value = client.call_raw(request)?;
            println!("{}", serde_json::to_string_pretty(&result)?);
        }
    }
    Ok(())
}

fn password(client: &mut Client, command: PasswordCommand) -> Result<()> {
    match command {
        PasswordCommand::Set { account } => {
            let password = if io::stdin().is_terminal() {
                rpassword::prompt_password(format!("Password for {account}: "))?
            } else {
                let mut line = String::new();
                io::stdin().read_line(&mut line)?;
                line.trim_end_matches(['\r', '\n']).to_owned()
            };
            if password.is_empty() {
                return Err("the password is empty".into());
            }
            client.call::<()>(&Request::SetPassword { account, password })?;
        }
        PasswordCommand::Check { account } => {
            let stored = client.call(&Request::HasPassword { account })?;
            println!("{}", if stored { "stored" } else { "not stored" });
        }
        PasswordCommand::Delete { account } => {
            client.call::<()>(&Request::DeletePassword { account })?;
        }
    }
    Ok(())
}

/// Understands the same words as quick add.
fn parse_day(text: &str) -> Result<Date> {
    if let Ok(date) = text.parse() {
        return Ok(date);
    }
    // Quick add always leaves a title, so give it one to tell apart from words
    // that it didn't understand.
    let titled = format!("x {text}");
    let parsed = QuickAdd::parse(
        &titled,
        &ZonedDateTime::now(),
        Settings::default().week_start,
    );
    match parsed.date {
        Some(date) if parsed.title == "x" => Ok(date),
        _ => Err(format!("\"{text}\" is not a day").into()),
    }
}

fn done_tasks(client: &mut Client) -> Result<Vec<Task>> {
    let since = Timestamp::now() - SignedDuration::from_hours(30 * 24);
    Ok(client.call(&Request::DoneTasks { since })?)
}

fn open_task(client: &mut Client, id: &str) -> Result<TaskId> {
    by_ending(id, &client.call::<Vec<Task>>(&Request::OpenTasks)?)
}

/// Endings, because ids made at about the same time start the same.
fn by_ending(ending: &str, tasks: &[Task]) -> Result<TaskId> {
    let ending = ending.to_lowercase();
    let mut found = tasks
        .iter()
        .map(|task| task.id)
        .filter(|id| !ending.is_empty() && id.to_string().ends_with(&ending));
    match (found.next(), found.next()) {
        (Some(id), None) => Ok(id),
        (Some(_), Some(_)) => Err(format!("more than one task id ends with {ending}").into()),
        (None, _) => Err(format!("no such task: {ending}").into()),
    }
}

fn by_name<'a, T>(name: &str, mut all: impl Iterator<Item = (T, &'a str)>) -> Result<T> {
    all.find(|(_, n)| n.to_lowercase() == name.to_lowercase())
        .map(|(id, _)| id)
        .ok_or_else(|| format!("there is no \"{name}\"").into())
}

#[cfg(test)]
mod tests {
    use seiton_core::ListId;

    use super::*;

    #[test]
    fn arguments_are_consistent() {
        use clap::CommandFactory;
        Cli::command().debug_assert();
    }

    #[test]
    fn days_as_dates_or_words() {
        let today = ZonedDateTime::now().date();
        assert_eq!(parse_day("2026-12-28").unwrap().to_string(), "2026-12-28");
        assert_eq!(parse_day("today").unwrap(), today);
        assert_eq!(parse_day("tomorrow").unwrap(), today.tomorrow().unwrap());
        assert!(parse_day("groceries tomorrow").is_err());
        assert!(parse_day("groceries").is_err());
    }

    #[test]
    fn a_short_id_must_be_unique() {
        let mut tasks = ["a", "b"].map(|t| Task::new(ListId::new(), t, Timestamp::UNIX_EPOCH));
        tasks[0].id = "019b0000-0000-7000-8000-00000000ab12".parse().unwrap();
        tasks[1].id = "019b0000-0000-7000-8000-00000000cd12".parse().unwrap();
        assert_eq!(by_ending("AB12", &tasks).unwrap(), tasks[0].id);
        assert!(by_ending("12", &tasks).is_err());
        assert!(by_ending("34", &tasks).is_err());
        assert!(by_ending("", &tasks).is_err());
    }
}
