use std::sync::{Mutex, OnceLock};

static HISTORY: OnceLock<Mutex<Vec<String>>> = OnceLock::new();

fn store() -> &'static Mutex<Vec<String>> {
    HISTORY.get_or_init(|| Mutex::new(Vec::new()))
}

pub fn add(command: &str) {
    store().lock().unwrap().push(command.to_string());
}

pub fn format_history() -> String {
    let history = store().lock().unwrap();
    let mut out = String::new();
    for (i, cmd) in history.iter().enumerate() {
        out.push_str(&format!("{:5}  {}\n", i + 1, cmd));
    }
    out
}