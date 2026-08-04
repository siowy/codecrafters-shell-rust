use std::io::Write;
use std::sync::{Mutex, OnceLock};

static HISTORY: OnceLock<Mutex<Vec<String>>> = OnceLock::new();
static LAST_APPENDED: OnceLock<Mutex<usize>> = OnceLock::new();

fn store() -> &'static Mutex<Vec<String>> {
    HISTORY.get_or_init(|| Mutex::new(Vec::new()))
}

fn last_appended() -> &'static Mutex<usize> {
    LAST_APPENDED.get_or_init(|| Mutex::new(0))
}

pub fn add(command: &str) {
    store().lock().unwrap().push(command.to_string());
}

pub fn all_entries() -> Vec<String> {
    store().lock().unwrap().clone()
}

pub fn append_to_file(path: &str) -> std::io::Result<()> {
    let history = store().lock().unwrap();
    let mut cursor = last_appended().lock().unwrap();

    let start = *cursor;
    if start >= history.len() { return Ok(()); }

    let mut contents = String::new();
    for cmd in &history[start..] {
        contents.push_str(cmd);
        contents.push('\n');
    }

    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)?;
    file.write_all(contents.as_bytes())?;

    *cursor = history.len();
    Ok(())
}

pub fn format_history(limit: Option<usize>) -> String {
    let history = store().lock().unwrap();

    let start = match limit {
        Some(n) => history.len().saturating_sub(n),
        None => 0,
    };

    let mut out: String = String::new();
    for (i, cmd) in history.iter().enumerate().skip(start) {
        out.push_str(&format!("{:5}  {}\n", i + 1, cmd));
    }
    out
}

pub fn load_from_file(path: &str) -> std::io::Result<()> {
    let contents: String = std::fs::read_to_string(path)?;
    let mut history = store().lock().unwrap();

    for line in contents.lines() {
        if !line.is_empty() {
            history.push(line.to_string());
        }
    }

    Ok(())
}

pub fn save_histfile_on_exit() {
    if let Ok(histfile) = std::env::var("HISTFILE") {
        if let Err(e) = save_to_file(&histfile) {
            eprintln!("history: {}: {}", histfile, e);
        }
    }
}

pub fn save_to_file(path: &str) -> std::io::Result<()> {
    let history = store().lock().unwrap();
    let mut contents: String = String::new();

    for cmd in history.iter() {
        contents.push_str(cmd);
        contents.push('\n');
    }

    std::fs::write(path, contents)
}
