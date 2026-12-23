//! The size limit and the plain words for what went wrong with a file (O8j).

// a test of the one module that touches the disk
#![allow(clippy::disallowed_methods)]

use rusty_calc::files::{MAX_FILE_SIZE, default_folder, read, startup_folder};

#[test]
fn a_file_of_the_most_size_is_read_and_one_byte_more_is_not() {
    let path = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("most.calc");
    let most = usize::try_from(MAX_FILE_SIZE).unwrap();
    std::fs::write(&path, "#".repeat(most)).unwrap();
    assert_eq!(read(&path).map(|t| t.len()), Ok(most));
    std::fs::write(&path, "#".repeat(most + 1)).unwrap();
    assert!(read(&path).is_err_and(|e| e.contains("1024 KB")));
}

#[test]
fn a_file_that_is_not_text_says_so() {
    let path = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("bytes.calc");
    std::fs::write(&path, [0xFF, 0xFE, 0x00]).unwrap();
    assert_eq!(read(&path), Err("it isn't a text file (UTF-8).".to_string()));
}

#[test]
fn the_folders_are_real_folders() {
    assert!(startup_folder().is_dir());
    assert!(default_folder().is_dir());
}
