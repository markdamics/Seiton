//! Keeps the database, answers clients on a Unix socket and shows reminders.

mod backups;
mod demo;
mod notifications;
mod reminders;
mod secrets;
mod server;

use std::{
    env,
    error::Error,
    fs::{self, DirBuilder, File},
    io,
    os::unix::{fs::DirBuilderExt, net::UnixDatagram, net::UnixListener},
    path::{Path, PathBuf},
    process::ExitCode,
    sync::Arc,
    thread,
};

use jiff::Timestamp;
use seiton_core::Store;
use signal_hook::{
    consts::{SIGINT, SIGTERM},
    iterator::Signals,
};

use notifications::Desktop;
use reminders::Reminders;
use server::Server;

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("seitond: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), Box<dyn Error>> {
    let mut signals = Signals::new([SIGINT, SIGTERM])?;

    let socket = seiton_api::socket_path()?;
    // Held until the process ends. Two services would show every reminder twice.
    let lock = File::create(socket.with_extension("lock"))?;
    if lock.try_lock().is_err() {
        return Err("already running".into());
    }

    if let Some(now) = demo::time_from_env()? {
        let server = Arc::new(Server::new(demo::store(&now)?, Some(now))?);
        serve(&server, &socket)?;
        signals.forever().next();
        remove_if_present(&socket)?;
        return Ok(());
    }

    let data = folder("XDG_DATA_HOME", ".local/share")?;
    let store = Store::open(data.join("seiton.db"), Timestamp::now)?;
    let reminded = folder("XDG_STATE_HOME", ".local/state")?.join("reminded-until");
    let server = Arc::new(Server::new(store, None)?);
    serve(&server, &socket)?;
    // Not waited for at the end: a backup that isn't finished doesn't count.
    thread::spawn({
        let server = Arc::clone(&server);
        move || backups::run(&server.store, &data.join("backups"))
    });
    let reminders = thread::spawn({
        let server = Arc::clone(&server);
        move || {
            let desktop = Desktop::new({
                let server = Arc::clone(&server);
                move |action, reminder| server.answer_reminder(action, reminder)
            });
            Reminders::new(desktop, reminded).run(&server.store, &server.wake)
        }
    });

    signals.forever().next();
    server.wake.stop();
    // It still has to note which reminders were shown.
    let _ = reminders.join();
    remove_if_present(&socket)?;
    Ok(())
}

/// Starts answering clients. The lock must be held.
fn serve(server: &Arc<Server>, socket: &Path) -> io::Result<()> {
    // With the lock held, a socket that is still there is left from a crash.
    remove_if_present(socket)?;
    let listener = UnixListener::bind(socket)?;
    let server = Arc::clone(server);
    thread::spawn(move || server.listen(&listener));
    tell_systemd_ready()
}

/// Seiton's own folder in one of the XDG base folders, created if needed.
fn folder(variable: &str, default: &str) -> Result<PathBuf, Box<dyn Error>> {
    let base = match env::var_os(variable).map(PathBuf::from) {
        // The specification says to ignore relative paths.
        Some(base) if base.is_absolute() => base,
        _ => env::home_dir().ok_or("no home folder")?.join(default),
    };
    let folder = base.join("seiton");
    // It will hold mail, so keep other users out.
    DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&folder)?;
    Ok(folder)
}

fn remove_if_present(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// For `Type=notify`, so that units started after this one find the socket.
fn tell_systemd_ready() -> io::Result<()> {
    if let Some(path) = env::var_os("NOTIFY_SOCKET") {
        UnixDatagram::unbound()?.send_to(b"READY=1", path)?;
    }
    Ok(())
}
