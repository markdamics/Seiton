use crate::model::TaskId;

pub type Result<T, E = Error> = std::result::Result<T, E>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("database error: {0}")]
    Database(#[from] rusqlite::Error),
    #[error("date or time error: {0}")]
    Time(#[from] jiff::Error),
    #[error("stored data could not be read: {0}")]
    Json(#[from] serde_json::Error),
    #[error("invalid repeat rule: {0}")]
    InvalidRule(String),
    #[error("the database is version {found}, but this app only knows up to {supported}")]
    NewerDatabase { found: u32, supported: u32 },
    #[error("no task with id {0}")]
    TaskNotFound(TaskId),
    #[error("it was deleted in the meantime")]
    Deleted,
    #[error("an event needs a date")]
    EventNeedsDate,
    #[error("the other device runs a version of Seiton that this one can't sync with")]
    OtherSyncFormat,
    #[error("the other device sent changes without the ones before them")]
    MissingChanges,
    #[error("{0}")]
    Invalid(&'static str),
}
