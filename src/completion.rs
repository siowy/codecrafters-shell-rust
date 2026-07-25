use super::builtins::BUILTINS;
use rustyline::completion::{Completer, Pair};
use rustyline::highlight::Highlighter;
use rustyline::hint::Hinter;
use rustyline::validate::Validator;
use rustyline::{Context, Helper};
use std::cell::RefCell;
use std::collections::HashSet;
use std::hash::Hash;
use std::time::{Duration, Instant};

const CACHE_TTL: Duration = Duration::from_secs(5);

struct ExecutableCache {
    names: Vec<String>,
    built_at: Instant,
}

pub struct ShellHelper {
    cache: RefCell<Option<ExecutableCache>>,
}

impl ShellHelper {
    pub fn new() -> Self {
        ShellHelper { cache: RefCell::new(None) }
    }

    fn executable_names(&self) -> Vec<String> {
        let mut cache = self.cache.borrow_mut();

        let needs_rebuild = match &*cache {
            None => true,
            Some(c) => c.built_at.elapsed() > CACHE_TTL,
        };

        if needs_rebuild {
            *cache = Some(ExecutableCache { names: scan_path_executables(), built_at: Instant::now() })
        }

        cache.as_ref().unwrap().names.clone()
    }
}

fn scan_path_executables() -> Vec<String> {
    let mut names: HashSet<String> = HashSet::new();

    let Some(path_var) = std::env::var_os("PATH") else { return Vec::new() };

    for dir in std::env::split_paths(&path_var) {
        let Ok(entries) = std::fs::read_dir(&dir) else { continue; };

        for entry in entries.flatten() {
            let Ok(file_name) = entry.file_name().into_string() else { continue; };
            let Ok(metadata) = entry.metadata() else { continue; };
            if is_executable(&entry.path(), &metadata) {
                names.insert(file_name);
            }
        }
    }
    let mut result: Vec<String> = names.into_iter().collect();
    result.sort();
    result
}

#[cfg(unix)]
fn is_executable(_path: &std::path::Path, metadata: &std::fs::Metadata) -> bool {
    use std::os::unix::fs::PermissionsExt;
    metadata.is_file() && metadata.permissions().mode() & 0o111 != 0
}

#[cfg(windows)]
fn is_executable(path: &std::path::Path, metadata: &std::fs::Metadata) -> bool {
    if !metadata.is_file() {
        return false;
    }

    let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
        return false;
    };

    let pathext = std::env::var("PATHEXT").unwrap_or_else(|_| ".EXE;.BAT;.CMD;.COM".to_string());

    pathext
        .split(';')
        .any(|valid_ext| valid_ext.trim_start_matches('.').eq_ignore_ascii_case(ext))
}

#[cfg(not(any(unix, windows)))]
fn is_executable(_path: &std::path::Path, metadata: &std::fs::Metadata) -> bool {
    metadata.is_file()
}

impl Completer for ShellHelper {
    type Candidate = Pair;
    
    fn complete(
        &self,
        line: &str,
        pos: usize,
        _ctx: &Context<'_>,
    ) -> rustyline::Result<(usize, Vec<Self::Candidate>)>
    {
        let text_before_cursor: &str = &line[..pos];

        let mut names: HashSet<String> = BUILTINS
            .iter()
            .filter(|cmd| cmd.starts_with(text_before_cursor))
            .map(|cmd| cmd.to_string())
            .collect();

        for exe in self.executable_names() {
            if exe.starts_with(text_before_cursor) {
                names.insert(exe);
            }
        }

        let mut sorted_names: Vec<String> = names.into_iter().collect();
        sorted_names.sort();

        let matches: Vec<Pair> = sorted_names
            .into_iter()
            .map(|name| Pair {
                display: name.clone(),
                replacement: name,
            })
            .collect();
        Ok((0, matches))
    }
}

impl Hinter for ShellHelper {
    type Hint = String;
}
impl Highlighter for ShellHelper {}
impl Validator for ShellHelper {}
impl Helper for ShellHelper {}
