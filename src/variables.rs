use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

static VARIABLES: OnceLock<Mutex<HashMap<String, String>>> = OnceLock::new();

fn store() -> &'static Mutex<HashMap<String, String>> {
    VARIABLES.get_or_init(|| Mutex::new(HashMap::new()))
}

pub fn set(name: &str, value: &str) {
    store().lock().unwrap().insert(name.to_string(), value.to_string());
}

pub fn get(name: &str) -> Option<String> {
    store().lock().unwrap().get(name).cloned()
}
