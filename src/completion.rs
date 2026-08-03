use crate::completions_registry;

use super::builtins::BUILTINS;
use rustyline::completion::{Completer, Pair};
use rustyline::highlight::Highlighter;
use rustyline::hint::Hinter;
use rustyline::validate::Validator;
use rustyline::{Context, Helper};
use std::cell::RefCell;
use std::collections::HashSet;
use std::fmt::format;
use std::process::Command;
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

fn find_word_start(line: &str, pos: usize) -> usize {
    line[..pos].rfind(char::is_whitespace).map(|i| i + 1).unwrap_or(0)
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
        let word_start: usize = find_word_start(line, pos);
        let word: &str = &line[word_start..pos];

        if word_start == 0 {
            let mut names: HashSet<String> = BUILTINS
                .iter()
                .filter(|cmd| cmd.starts_with(word))
                .map(|cmd| cmd.to_string())
                .collect();

            for exe in self.executable_names() {
                if exe.starts_with(word) {
                    names.insert(exe);
                }
            }

            let mut sorted: Vec<String> = names.into_iter().collect();
            sorted.sort();
            
            let matches = sorted
                .into_iter()
                .map(|name| Pair { display: name.clone(), replacement: format!("{} ", name) })
                .collect();

            Ok((word_start, matches))
        } else {
            let command_name: &str = line.split_whitespace().next().unwrap_or("");

            if let Some(script_path) = completions_registry::lookup(command_name) {
                let prev_word: String = find_previous_word(line, word_start);
                Ok((word_start, run_completer_script(&script_path, command_name, word, &prev_word, line, pos)))
            } else {
                Ok((word_start, complete_filename(word)))
            }
        } 
    }
}

fn complete_filename(prefix: &str) -> Vec<Pair> {
    let (dir_part, name_preifx) = match prefix.rfind('/') {
        Some(idx) => (&prefix[..=idx], &prefix[idx + 1..]),
        None => ("", prefix),
    };

    let search_dir = if dir_part.is_empty() { "." } else { dir_part };

    let Ok(entries) = std::fs::read_dir(search_dir) else {
        return Vec::new();
    };

    let mut matches: Vec<std::fs::DirEntry> = entries
        .flatten()
        .filter(|entry| {
            entry
                .file_name()
                .into_string()
                .map(|name| name.starts_with(name_preifx))
                .unwrap_or(false)
        })
        .collect();

    matches.sort_by_key(|e| e.file_name());

    matches
        .into_iter()
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            let is_dir = entry.metadata().map(|m| m.is_dir()).unwrap_or(false);
            let full_path = format!("{}{}", dir_part, name);
            let display = if is_dir { format!("{}/", name) } else { name };
            let replacement = if is_dir { format!("{}/", full_path) } else { format!("{} ", full_path) };

            Some(Pair { display, replacement })
        })
        .collect()
}

fn find_previous_word(line: &str, word_start: usize) -> String {
    let before: &str = line[..word_start].trim_end();

    match before.rfind(char::is_whitespace) {
        Some(idx) => before[idx + 1..].to_string(),
        None => before.to_string(),
    }
}

fn run_completer_script(
    script_path: &str,
    cmd: &str,
    word: &str,
    prev_word: &str,
    line: &str,
    pos: usize
) -> Vec<Pair> {
    let output = match Command::new(script_path)
        .arg(cmd)
        .arg(word)
        .arg(prev_word)
        .env("COMP_LINE", line)
        .env("COMP_POINT", pos.to_string())
        .output()
    {
        Ok(o) => o,
        Err(_) => return Vec::new(),
    };

    let stdout = String::from_utf8_lossy(&output.stdout);

    let mut candidates: Vec<String> = stdout
        .lines()
        .map(|s: &str| s.to_string())
        .filter(|s: &String| !s.is_empty())
        .collect();

    candidates.sort();
    candidates
        .into_iter()
        .map(|name| Pair {
            display: name.clone(),
            replacement: format!("{} ", name),
        })
        .collect()
}

impl Hinter for ShellHelper {
    type Hint = String;
}
impl Highlighter for ShellHelper {}
impl Validator for ShellHelper {}
impl Helper for ShellHelper {}
