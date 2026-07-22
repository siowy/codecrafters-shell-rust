#[allow(unused_imports)]
use std::fs::File;
use std::fs::OpenOptions;
use std::io::{self, Write};
use std::process::Command;

const BUILTINS: &[&str] = &["cd", "echo", "exit", "pwd", "type"];

#[derive(PartialEq)]
enum QuoteState {
    None,
    Single,
    Double,
}

struct ParsedCommand {
    cmd: String,
    args: Vec<String>,
    stdout_redirect: Option<String>,
    stdout_append: bool,
    stderr_redirect: Option<String>,
    stderr_append: bool,
}

fn main() {
    loop {
        print!("$ ");
        io::stdout().flush().unwrap();

        let mut input: String = String::new();
        io::stdin().read_line(&mut input).unwrap();

        let input: &str = input.trim();
        if input.is_empty() {
            continue;
        }

        let tokens: Vec<String> = tokenise(input);

        let Some(parsed) = parse_cmd(tokens) else { continue };

        let (stdout, stderr) = match parsed.cmd.as_str() {
            "exit" => {
                let code = parsed.args.first()
                    .and_then(|s| s.parse::<i32>().ok())
                    .unwrap_or(0);
                std::process::exit(code);
            },
            "cd" => handle_cd(&parsed.args),
            "echo" => handle_echo(&parsed.args),
            "pwd" => handle_pwd(),
            "type" => handle_type(&parsed.args),
            _ => {
                if which::which(&parsed.cmd).is_ok() {
                    handle_executable(&parsed.cmd, &parsed.args)
                } else {
                    (String::new(), format!("{}: command not found\n", parsed.cmd))
                }
            }
        };

        write_stream(stdout, parsed.stdout_redirect, parsed.stdout_append, false);
        write_stream(stderr, parsed.stderr_redirect, parsed.stderr_append, true);
    }
}

fn handle_cd(args: &[String]) -> (String, String) {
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

fn handle_echo(args: &[String]) -> (String, String) {
    (format!("{}\n", args.join(" ")), String::new())
}

fn handle_executable(cmd: &String, args: &[String]) -> (String, String) {
    match Command::new(cmd).args(args).output() {
        Ok(output) => (
            String::from_utf8_lossy(&output.stdout).into_owned(),
            String::from_utf8_lossy(&output.stderr).into_owned(),
        ),
        Err(e) => (String::new(), format!("{}: {}\n", cmd, e)),
    }
}

fn handle_pwd() -> (String, String) {
    match std::env::current_dir() {
        Ok(path) => (format!("{}\n", path.display()), String::new()),
        Err(e) => (String::new(), format!("pwd: {}\n", e)),
    }
}

fn handle_type(args: &[String]) -> (String, String) {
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

fn is_builtin(cmd: &str) -> bool {
    BUILTINS.contains(&cmd)
}

fn parse_cmd(tokens: Vec<String>) -> Option<ParsedCommand> {
    let mut iter: std::vec::IntoIter<String> = tokens.into_iter();
    let cmd: String = iter.next()?;
    let mut args: Vec<String> = Vec::new();
    let mut stdout_redirect: Option<String> = None;
    let mut stdout_append: bool = false;
    let mut stderr_redirect: Option<String> = None;
    let mut stderr_append: bool = false;

    let mut tokens: std::iter::Peekable<std::vec::IntoIter<String>> = iter.peekable();
    while let Some(tok) = tokens.next() {
        match tok.as_str() {
            ">" | "1>" => {
                stdout_redirect = tokens.next();
                stdout_append = false;
            }
            ">>" | "1>>" => {
                stdout_redirect = tokens.next();
                stdout_append = true;
            }
            "2>" => {
                stderr_redirect = tokens.next();
                stderr_append = false;
            }
            "2>>" => {
                stderr_redirect = tokens.next();
                stderr_append = true;
            }
            _ => args.push(tok),
        }
    }
    Some(ParsedCommand { cmd, args, stdout_redirect, stdout_append, stderr_redirect, stderr_append })
}

fn tokenise(input: &str) -> Vec<String> {
    let mut tokens: Vec<String> = Vec::new();
    let mut current: String = String::new();
    let mut quote_state: QuoteState = QuoteState::None;
    let mut in_token: bool = false;

    let mut chars: std::iter::Peekable<std::str::Chars<'_>> = input.chars().peekable();

    while let Some(c) = chars.next() {
        match c {
            '\\' if quote_state == QuoteState::None => {
                if let Some(next_c) = chars.next() {
                    current.push(next_c);
                    in_token = true;
                }
            }

            '\\' if quote_state == QuoteState::Double => {
                match chars.peek() {
                    Some('"') | Some('\\') => {
                        current.push(chars.next().unwrap());
                    }
                    _ => {
                        current.push('\\');
                    }
                }
                in_token = true;
            }

            '\'' if quote_state == QuoteState::None => {
                quote_state = QuoteState::Single;
                in_token = true;
            }

            '\'' if quote_state == QuoteState::Single => {
                quote_state = QuoteState::None;
            }

            '"' if quote_state == QuoteState::None => {
                quote_state = QuoteState::Double;
                in_token = true;
            }

            '"' if quote_state == QuoteState::Double => {
                quote_state = QuoteState::None;
            }

            '>' if quote_state == QuoteState::None => {
                let is_append = chars.peek() == Some(&'>');
                
                if is_append {
                    chars.next();
                }

                let fd_prefix: Option<String> = if in_token && (current == "1" || current == "2") {
                    let prefix: String = current.clone();
                    current.clear();
                    in_token = false;
                    Some(prefix)
                } else {
                    None
                };
                
                if in_token {
                    tokens.push(std::mem::take(&mut current));
                    in_token = false;
                }

                let op = match (fd_prefix.as_deref(), is_append) {
                    (Some("2"), true) => "2>>",
                    (Some("2"), false) => "2>",
                    (Some("1"), true) => "1>>",
                    (_, true) => ">>",
                    (_, false) => ">",
                };

                tokens.push(op.to_string());
            }

            c if c.is_whitespace() && quote_state == QuoteState::None => {
                if in_token {
                    tokens.push(std::mem::take(&mut current));
                    in_token = false
                }
            }

            c => {
                current.push(c);
                in_token = true;
            }
        }
    }

    if in_token {
        tokens.push(current);
    }

    tokens
}

fn write_stream(text: String, redirect: Option<String>, append: bool, is_stderr: bool) {
    match redirect {
        Some(path) => {
            let file_result = if append {
                OpenOptions::new().create(true).append(true).open(&path)
            } else {
                File::create(&path)
            };

            match file_result {
                Ok(mut file) => {
                    if !text.is_empty() {
                        if let Err(e) = file.write_all(text.as_bytes()) {
                            eprintln!("Failed to write to {}: {}", path, e);
                        }
                    }
                },
                Err(e) => {
                    eprintln!("Failed to open {}: {}", path, e);
                },
            }
        }
        None => {
            if !text.is_empty() {
                if is_stderr {
                    eprint!("{}", text);
                } else {
                    print!("{}", text);
                }
            }
        }
    }
}
