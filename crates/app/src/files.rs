//! Reading and writing `.calc` files, and the native file dialogs: the only code in the
//! workspace that touches the disk.
//!
//! The workspace bans file I/O (`clippy.toml`) so the core stays replicable: what a
//! document is, and how a script becomes one, lives in `document::script`, as pure
//! functions. The app opts out of the bans here, one function at a time.

use std::path::{Path, PathBuf};

pub const EXTENSION: &str = "calc";
const FILTER_NAME: &str = "Calcutorium scenes";
/// Larger files are refused before reading. (A script has at most
/// `document::script::MAX_LINES` lines; real ones are a few hundred bytes.)
pub const MAX_FILE_SIZE: u64 = 1 << 20;

/// A typed path, ready to use: `.calc` added if it has no extension, and a relative path
/// put in `folder`. (The app passes the current file's folder, or Documents: the folder the
/// app started in means nothing when it was started from a shortcut.)
pub fn calc_path(typed: &str, folder: &Path) -> PathBuf {
    let mut path = folder.join(typed); // join keeps an absolute `typed` as it is
    if path.extension().is_none() {
        path.set_extension(EXTENSION);
    }
    std::path::absolute(&path).unwrap_or(path)
}

/// Where files go when there's no current file: Documents (wherever Windows keeps it,
/// OneDrive included), or the starting folder if there isn't one.
pub fn default_folder() -> PathBuf {
    dirs::document_dir().unwrap_or_else(startup_folder)
}

/// The folder the app was started in: for paths given on the command line, which a shell
/// means relative to it.
#[allow(clippy::disallowed_methods)] // the app's command line is relative to where it started
pub fn startup_folder() -> PathBuf {
    std::env::current_dir().unwrap_or_default()
}

/// The file's text, or why it couldn't be read.
#[allow(clippy::disallowed_methods)] // the app's one file read
pub fn read(path: &Path) -> Result<String, String> {
    let size = std::fs::metadata(path).map_err(describe)?.len();
    if size > MAX_FILE_SIZE {
        return Err(format!("it's {} KB, and the most is {} KB.", size / 1024, MAX_FILE_SIZE / 1024));
    }
    std::fs::read_to_string(path).map_err(describe)
}

/// Write `text` to `path`. It goes to a temporary file next to it first, then replaces
/// `path` in one step, so a failed save never leaves half a file behind.
#[allow(clippy::disallowed_methods)] // the app's one file write
pub fn write(path: &Path, text: &str) -> Result<(), String> {
    let mut temporary = path.as_os_str().to_owned();
    temporary.push(".saving");
    let temporary = PathBuf::from(temporary);
    std::fs::write(&temporary, text).map_err(describe)?;
    std::fs::rename(&temporary, path).map_err(|e| {
        let _ = std::fs::remove_file(&temporary);
        describe(e)
    })
}

fn describe(error: std::io::Error) -> String {
    match error.kind() {
        std::io::ErrorKind::NotFound => "there's no such file.".to_string(),
        std::io::ErrorKind::PermissionDenied => "permission denied.".to_string(),
        std::io::ErrorKind::InvalidData => "it isn't a text file (UTF-8).".to_string(),
        _ => error.to_string(),
    }
}

/// The Open dialog, starting in `folder`. `None` if cancelled.
pub fn pick_open(folder: &Path) -> Option<PathBuf> {
    dialog(folder).set_title("Open").pick_file()
}

/// The Save As dialog, starting in `folder` and suggesting `name`. `None` if cancelled.
pub fn pick_save(folder: &Path, name: Option<&str>) -> Option<PathBuf> {
    let name = name.unwrap_or("untitled.calc");
    let path = dialog(folder).set_title("Save As").set_file_name(name).save_file()?;
    Some(calc_path(&path.to_string_lossy(), folder))
}

fn dialog(folder: &Path) -> rfd::FileDialog {
    rfd::FileDialog::new().add_filter(FILTER_NAME, &[EXTENSION]).set_directory(folder)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `rest` under a root that is absolute on this platform. A drive letter is absolute
    /// only on Windows (`C:/math` is a *relative* path everywhere else, so `calc_path`
    /// would rightly put it in the folder), and these tests are about what `calc_path`
    /// does with an absolute one.
    fn root(rest: &str) -> PathBuf {
        PathBuf::from(if cfg!(windows) { format!("C:/{rest}") } else { format!("/{rest}") })
    }

    #[test]
    fn calc_is_added_only_without_an_extension() {
        let folder = root("math");
        assert_eq!(calc_path("hw3", &folder), root("math/hw3.calc"));
        assert_eq!(calc_path("hw3.calc", &folder), root("math/hw3.calc"));
        assert_eq!(calc_path("notes.txt", &folder), root("math/notes.txt"));
    }

    #[test]
    fn relative_paths_go_in_the_folder_and_absolute_ones_stay() {
        let folder = root("math/calc3");
        assert_eq!(calc_path("week2/hw3", &folder), root("math/calc3/week2/hw3.calc"));
        // an absolute path is kept as it is, folder or no folder (another drive on Windows)
        let (elsewhere, kept) = if cfg!(windows) {
            ("D:/other/hw3", "D:/other/hw3.calc")
        } else {
            ("/other/hw3", "/other/hw3.calc")
        };
        assert_eq!(calc_path(elsewhere, &folder), PathBuf::from(kept));
    }

    #[test]
    fn going_up_is_normalised_only_where_the_platform_can() {
        // `std::path::absolute` folds `..` away on Windows; POSIX keeps it, because
        // `a/../b` and `b` are different files when `a` is a symlink. Both spellings name
        // the same file here, so the app is right either way — but it is a real difference
        // and the test says which it is rather than assuming one platform.
        let up = calc_path("../linalg/hw1", &root("math/calc3"));
        let expected =
            if cfg!(windows) { root("math/linalg/hw1.calc") } else { root("math/calc3/../linalg/hw1.calc") };
        assert_eq!(up, expected);
    }
}
