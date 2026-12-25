//! The SQLite that comes with Windows, only as much as needed to edit the history of Firefox.

use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::path::Path;
use std::ptr::null_mut;

windows_link::link!("winsqlite3.dll" "system" fn sqlite3_open_v2(file: *const c_char, db: *mut *mut c_void, flags: c_int, vfs: *const c_char) -> c_int);
windows_link::link!("winsqlite3.dll" "system" fn sqlite3_close(db: *mut c_void) -> c_int);
windows_link::link!("winsqlite3.dll" "system" fn sqlite3_errmsg(db: *mut c_void) -> *const c_char);
windows_link::link!("winsqlite3.dll" "system" fn sqlite3_prepare_v2(db: *mut c_void, sql: *const c_char, bytes: c_int, statement: *mut *mut c_void, tail: *mut *const c_char) -> c_int);
windows_link::link!("winsqlite3.dll" "system" fn sqlite3_step(statement: *mut c_void) -> c_int);
windows_link::link!("winsqlite3.dll" "system" fn sqlite3_column_text(statement: *mut c_void, column: c_int) -> *const c_char);
windows_link::link!("winsqlite3.dll" "system" fn sqlite3_finalize(statement: *mut c_void) -> c_int);

const ROW: c_int = 100;
const DONE: c_int = 101;

/// An open database. Errors are for diagnosing, not for the user.
pub struct Database(*mut c_void);

impl Drop for Database {
    fn drop(&mut self) {
        // SAFETY: opened in `open`, closed only here and with no statement left.
        unsafe { sqlite3_close(self.0) };
    }
}

impl Database {
    /// The file must exist.
    pub fn open(path: &Path, write: bool) -> Result<Self, String> {
        const READ_ONLY: c_int = 1;
        const READ_WRITE: c_int = 2;
        let path = CString::new(path.to_string_lossy().as_bytes()).map_err(|e| e.to_string())?;
        let mut db = null_mut();
        // SAFETY: valid path and output. SQLite returns a handle to be closed even when it fails.
        let code = unsafe {
            sqlite3_open_v2(path.as_ptr(), &mut db, if write { READ_WRITE } else { READ_ONLY }, std::ptr::null())
        };
        let db = Self(db);
        if code == 0 { Ok(db) } else { Err(format!("code {code}")) }
    }

    fn error(&self) -> String {
        // SAFETY: the text belongs to SQLite and is copied at once.
        unsafe { CStr::from_ptr(sqlite3_errmsg(self.0)) }.to_string_lossy().into_owned()
    }

    /// Runs a single statement and returns its first column.
    pub fn query(&self, sql: &str) -> Result<Vec<String>, String> {
        let text = CString::new(sql).map_err(|e| e.to_string())?;
        let mut statement = null_mut();
        // SAFETY: the statement is used and finalized here, and each text is copied before the next step.
        unsafe {
            if sqlite3_prepare_v2(self.0, text.as_ptr(), -1, &mut statement, null_mut()) != 0 {
                return Err(self.error());
            }
            let mut rows = Vec::new();
            let result = loop {
                match sqlite3_step(statement) {
                    ROW => {
                        let value = sqlite3_column_text(statement, 0);
                        rows.push(if value.is_null() {
                            String::new()
                        } else {
                            CStr::from_ptr(value).to_string_lossy().into_owned()
                        });
                    }
                    DONE => break Ok(()),
                    _ => break Err(self.error()),
                }
            };
            sqlite3_finalize(statement);
            result.map(|()| rows)
        }
    }

    pub fn run(&self, sql: &str) -> Result<(), String> {
        self.query(sql).map(drop)
    }

    pub fn number(&self, sql: &str) -> Result<u64, String> {
        self.query(sql)?.first().and_then(|t| t.parse().ok()).ok_or_else(|| "not a number".into())
    }
}
