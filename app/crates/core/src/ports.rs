//! What the core needs from outside.

use crate::change::{KeyNode, RegValue, Root};
use crate::cleanup::{App, Balance, Finding, Piece, Progress, Zone};
use crate::engine::{Entry, Outcome};
use crate::message::Message;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cause {
    NotFound,
    Denied,
    Other,
}

/// Failure of a system operation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SystemError {
    pub cause: Cause,
    pub code: u32,
    pub message: Message,
}

impl SystemError {
    /// With the key of its explanation.
    pub fn new(key: &str) -> Self {
        Self { cause: Cause::Other, code: 0, message: Message::new(key) }
    }

    /// Explanation for the user.
    pub fn reason(&self) -> Message {
        if self.cause == Cause::Denied { Message::new("errors.denied") } else { self.message.clone() }
    }
}

pub type SysResult<T> = Result<T, SystemError>;

/// Why none of these keys could be read. A missing one is fine: it only means that there is nothing in it.
pub fn failure_reading(registry: &dyn Registry, keys: &[(Root, String)]) -> Option<Message> {
    keys.iter().find_map(|(root, key)| match registry.subkeys(*root, key) {
        Err(e) if e.cause != Cause::NotFound => Some(e.message),
        _ => None,
    })
}

/// The Windows registry. `Root::User` is the branch of the user the adapter was created for.
pub trait Registry {
    fn exists(&self, root: Root, key: &str) -> bool;
    /// `None` if the key or the value does not exist.
    fn read(&self, root: Root, key: &str, value: &str) -> SysResult<Option<RegValue>>;
    fn values(&self, root: Root, key: &str) -> SysResult<Vec<(String, RegValue)>>;
    fn subkeys(&self, root: Root, key: &str) -> SysResult<Vec<String>>;
    fn create(&self, root: Root, key: &str) -> SysResult<()>;
    /// Creates the key if needed.
    fn write(&self, root: Root, key: &str, value: &str, data: &RegValue) -> SysResult<()>;
    fn remove_value(&self, root: Root, key: &str, value: &str) -> SysResult<()>;
    /// Deletes the key and everything in it.
    fn delete(&self, root: Root, key: &str) -> SysResult<()>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ServiceState {
    /// Start type, with the Windows numbers.
    pub start_type: u32,
    pub delayed: bool,
    pub running: bool,
}

#[derive(Clone, Debug)]
pub struct ServiceDetail {
    pub start_type: u32,
    pub running: bool,
    pub visible: String,
    pub path: String,
    /// `None` if Windows does not allow querying them.
    pub active_dependents: Option<Vec<String>>,
}

pub trait Services {
    /// Checks that the Service Control Manager can be queried.
    fn check(&self) -> SysResult<()>;
    fn exists(&self, name: &str) -> bool;
    fn status(&self, name: &str) -> SysResult<ServiceState>;
    /// For display. `None` if it is not fully installed.
    fn detail(&self, name: &str) -> SysResult<Option<ServiceDetail>>;
    fn set_start_type(&self, name: &str, start_type: u32) -> SysResult<()>;
    fn set_delayed(&self, name: &str, delayed: bool) -> SysResult<()>;
    /// Asks it to stop and waits a little. Returns whether it ended up stopped.
    fn stop(&self, name: &str) -> bool;
    /// It is not an error if it was already running.
    fn start(&self, name: &str) -> SysResult<()>;
    fn delete_service(&self, name: &str) -> SysResult<()>;
    /// Creates it again, with no need to restart Windows, with every value of its key.
    fn recreate(&self, name: &str, content: &[KeyNode]) -> SysResult<()>;
}

pub trait Tasks {
    /// `None` if the task does not exist; otherwise, whether it is enabled.
    fn enabled(&self, path: &str) -> SysResult<Option<bool>>;
    fn set_enabled(&self, path: &str, enabled: bool) -> SysResult<()>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileState {
    Exists,
    Missing,
    /// It is on a drive that is not connected right now, or it could not be checked.
    Unchecked,
}

#[derive(Clone, Debug)]
pub struct Child {
    pub path: PathBuf,
    pub name: String,
    pub is_regular_file: bool,
    pub is_folder: bool,
    pub is_link: bool,
}

pub trait Files {
    fn status(&self, path: &Path) -> FileState;
    fn children_of(&self, folder: &Path) -> Vec<Child>;
    /// What a folder takes up. `None` if there is none at that path, or if it is or goes through a link.
    fn folder_size(&self, folder: &Path) -> Option<u64>;
    /// Content of a shortcut. Fails if the path actually leads somewhere else.
    fn read_shortcut(&self, path: &Path) -> SysResult<Vec<u8>>;
    /// Only deletes it if it still has the expected content.
    fn remove_shortcut(&self, path: &Path, expected: &[u8]) -> SysResult<()>;
    /// If there is another one in its place, it is respected.
    fn restore_shortcut(&self, path: &Path, bytes: &[u8]) -> SysResult<()>;
}

/// What Windows knows about the installed programs.
pub trait Programs {
    /// Replaces environment variables, such as `%windir%`.
    fn expand(&self, text: &str) -> String;
    fn shortcut_target(&self, shortcut: &Path) -> Option<PathBuf>;
    /// Description and company declared by an executable.
    fn version(&self, path: &Path) -> Option<(String, String)>;
    /// Name in the user's language from a reference such as `@{package?ms-resource:…}`.
    fn translate(&self, resource: &str) -> Option<String>;
    /// The icon at that position of a file, as an image `side` pixels wide with its own format.
    fn icon(&self, path: &Path, position: i32, side: u16) -> Option<Vec<u8>>;
    /// The icon of a Microsoft Store app, by the family of its package.
    fn app_icon(&self, family: &str, side: u16) -> Option<Vec<u8>>;
}

/// The machine as seen by a user. It is created on the thread that uses it.
pub struct System {
    pub registry: Box<dyn Registry>,
    pub services: Box<dyn Services>,
    pub tasks: Box<dyn Tasks>,
    pub files: Box<dyn Files>,
    pub programs: Box<dyn Programs>,
}

/// Where the history is stored. Errors explain to the user what failed.
pub trait HistoryStore {
    /// From newest to oldest.
    fn read(&self) -> Result<Vec<Entry>, Message>;
    fn open(&self, operation: &str, id: &str) -> Result<Entry, Message>;
    /// Stores the entry with its backup. If it fails, nothing must be changed.
    fn save(&self, entry: &Entry) -> Result<(), Message>;
    fn close(&self, operation: &str, id: &str, outcome: &Outcome) -> Result<(), Message>;
}

pub enum Failure {
    /// The administrator permission was not accepted.
    Rejected,
    Other(Message),
}

/// Runs a command with administrator rights and waits for it to finish.
pub trait Elevator {
    fn ask(&self, arguments: &str) -> Result<(), Failure>;
}

/// Measures and deletes files and traces. There is no way back.
pub trait Cleaner: Sync {
    fn analyze(&self, zone: &'static Zone, cancelled: &dyn Fn() -> bool) -> Finding;
    /// Says how it goes, and leaves the rest as it is if it is asked to stop.
    fn delete(&self, pieces: &[Piece], progress: &Progress) -> Balance;
}

/// The browsers of the user, as programs that may be running.
pub trait Apps {
    /// Which of those are open, even if only in the background.
    fn open(&self, among: &[App]) -> Vec<App>;
    /// Closes it and waits a little. Returns whether it ended up closed. Forcing it may lose what was
    /// not saved, so it is only for when the user asks for it.
    fn close(&self, app: App, force: bool) -> bool;
}

/// What the user asks to do with a program. It is done with their own rights: Windows or the program ask for more.
pub trait Uninstaller {
    /// Opens it and waits until `gone`, until nothing of what it opened is left running or until `stopped`.
    fn run(
        &self,
        program: &Path,
        arguments: &str,
        gone: &dyn Fn() -> bool,
        stopped: &dyn Fn() -> bool,
    ) -> Result<(), Failure>;
}

/// A folder that could not be sent to the Recycle Bin.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stayed {
    pub path: PathBuf,
    /// It only failed for lack of rights, not because it is in use.
    pub needs_administrator: bool,
}

/// Sends folders to the Recycle Bin, with the rights of the process that asks for it.
pub trait Recycler {
    /// Returns those that are still in their place.
    fn recycle(&self, folders: &[PathBuf]) -> Vec<Stayed>;
    fn is_there(&self, folder: &Path) -> bool;
}

/// How the elevated process hands back the result of a cleanup.
pub trait Mailbox {
    fn leave(&self, operation: &str, balance: Balance) -> Result<(), Message>;
    fn collect_balance(&self, operation: &str) -> Result<Balance, Message>;
}
