use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::OnceLock;

static REGISTRY: OnceLock<Mutex<HashMap<String, String>>> = OnceLock::new();

fn registry() -> &'static Mutex<HashMap<String, String>> {
    REGISTRY.get_or_init(|| Mutex::new(HashMap::new()))
}

pub fn register(cmd: String, script_path: String) {
    registry().lock().unwrap().insert(cmd, script_path);
}

pub fn lookup(cmd: &str) -> Option<String> {
    registry().lock().unwrap().get(cmd).cloned()
}

pub fn remove(cmd: &str) {
    registry().lock().unwrap().remove(cmd);
}
