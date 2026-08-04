use rustyline::completion;

use crate::completions_registry;
use crate::history::{append_to_file, format_history, load_from_file, save_to_file};
use crate::parser::parse_cmd;
use crate::variables::get;

pub const BUILTINS: &[&str] = &["cd", "complete", "declare", "echo", "exit", "history", "jobs", "pwd", "type"];

pub fn handle_cd(args: &[String]) -> (String, String) {
    let Some(arg) = args.first() else {
        return (String::new(), "cd: missing argument\n".to_string());
    };

    let path_buf = if arg == "~" || arg.starts_with("~/") {
        match dirs::home_dir() {
            Some(home) if arg == "~" => home,
            Some(home) => home.join(&arg[2..]),
            None => return (String::new(), "cd: could not determine home directory\n".to_string()),
        }
    } else {
        std::path::PathBuf::from(arg)
    };

    if !path_buf.is_dir() {
        return (String::new(), format!("cd: {}: No such file or directory\n", path_buf.display()));
    }

    match std::env::set_current_dir(&path_buf) {
        Ok(_) => (String::new(), String::new()),
        Err(e) => (String::new(), format!("cd: {}\n", e)),
    }
}

pub fn handle_complete(args: &[String]) -> (String, String) {
    match args {
        [flag, path, cmd] if flag == "-C" => {
            completions_registry::register(cmd.clone(), path.clone());
            (String::new(), String::new())
        }
        [flag, cmd] if flag == "-p" => {
            match completions_registry::lookup(cmd) {
                Some(path) => {
                    (format!("complete -C '{}' {}\n", path, cmd), String::new())
                }
                None => {
                    (String::new(), format!("complete: {}: no completion specification\n", cmd))
                }
            }
        }
        [flag, cmd] if flag == "-r" => {
            completions_registry::remove(cmd);
            (String::new(), String::new())
        }
        _ => (String::new(), "complete: usage: complete -C script command | complete -p command\n".to_string()),
    }
}

pub fn handle_declare(args: &[String]) -> (String, String) {
    match args {
        [assignment] if assignment.contains('=') => {
            let (name, value) = assignment.split_once('=').unwrap();

            if crate::variables::is_valid_identifier(name) {
                crate::variables::set(name, value);
                (String::new(), String::new())
            } else {
                (String::new(), format!("declare: `{}': not a valid identifier\n", assignment))
            }
        }
        [flag, name] if flag == "-p" => {
            match crate::variables::get(name) {
                Some(value) => {
                    (format!("declare -- {}=\"{}\"\n", name, value), String::new())
                }
                None => {
                    (String::new(), format!("declare: {}: not found\n", name))
                }
            }
        }
        _ => {
            (String::new(), "declare: usage: declare -p name | declare name=value\n".to_string())
        }
    }
}

pub fn handle_echo(args: &[String]) -> (String, String) {
    (format!("{}\n", args.join(" ")), String::new())
}

pub fn handle_history(args: &[String]) -> (String, String) {
    match args {
        [flag, path] if flag == "-a" => {
            match append_to_file(path) {
                Ok(()) => (String::new(), String::new()),
                Err(e) => (String::new(), format!("history: {}: {}\n", path, e)),
            }
        },
        [flag, path] if flag == "-r" => {
            match load_from_file(path) {
                Ok(()) => (String::new(), String::new()),
                Err(e) => (String::new(), format!("history: {}: {}\n", path, e)),
            }
        },
        [flag, path] if flag == "-w" => {
            match save_to_file(path) {
                Ok(()) => (String::new(), String::new()),
                Err(e) => (String::new(), format!("history: {}: {}\n", path, e)),
            }
        }
        [n] => {
            match n.parse::<usize>() {
                Ok(limit) => (format_history(Some(limit)), String::new()),
                Err(_) => (String::new(), format!("history: {}: numeric argument required\n", n)),
            }
        },
        [] => (format_history(None), String::new()),
        _ => (String::new(), "history: usage: history [n] | history -r file | history -w file\n".to_string()),
    }
}

pub fn handle_jobs(_args: &[String]) -> (String, String) {
    (crate::jobs::list_jobs(), String::new())
}

pub fn handle_pwd() -> (String, String) {
    match std::env::current_dir() {
        Ok(path) => (format!("{}\n", path.display()), String::new()),
        Err(e) => (String::new(), format!("pwd: {}\n", e)),
    }
}

pub fn handle_type(args: &[String]) -> (String, String) {
    if args.is_empty() {
        return (String::new(), "type: missing argument\n".to_string());
    }

    let mut out: String = String::new();
    for cmd in args {
        if is_builtin(cmd) {
            out.push_str(&format!("{} is a shell builtin\n", cmd));
        } else if let Ok(path) = which::which(cmd) {
            out.push_str(&format!("{} is {}\n", cmd, path.display()));
        } else {
            out.push_str(&format!("{}: not found\n", cmd));
        }
    }
    (out, String::new())
}

pub fn is_builtin(cmd: &str) -> bool {
    BUILTINS.contains(&cmd)
}
