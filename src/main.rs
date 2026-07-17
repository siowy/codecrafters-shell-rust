#[allow(unused_imports)]
use std::fs::File;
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
        let output = match parsed.cmd.as_str() {
            "exit" => {
                let code = parsed.args.first()
                    .and_then(|s| s.parse::<i32>().ok())
                    .unwrap_or(0);
                std::process::exit(code);
            },
            "cd" => { handle_cd(&parsed.args); None },
            "echo" => Some(handle_echo(&parsed.args)),
            "pwd" => Some(handle_pwd()),
            "type" => Some(handle_type(&parsed.args)),
            _ => {
                if let Ok(_) = which::which(&parsed.cmd) {
                    Some(handle_executable(&parsed.cmd, &parsed.args))
                } else {
                    println!("{}: command not found", parsed.cmd);
                    None
                }
            }
        };

        if let Some(text) = output {
            match parsed.stdout_redirect {
                Some(ref path) => {
                    match File::create(path) {
                        Ok(mut file) => {
                            if let Err(e) = file.write_all(text.as_bytes()) {
                                eprintln!("Failed to write to {}: {}", path, e);
                            }
                        },
                        Err(e) => eprintln!("Failed to open {}: {}", path, e),
                    }
                }
                None => print!("{}", text),
            }
        }
    }
}

fn handle_cd(args: &[String]) {
    let Some(arg) = args.first() else {
        println!("cd: missing argument");
        return
    };

    let path_buf = if arg == "~" || arg.starts_with("~/") {
        match dirs::home_dir() {
            Some(home) if arg == "~" => home,
            Some(home) => home.join(&arg[2..]),
            None => {
                eprintln!("Failed to obtain home directory");
                return
            }
        }
    } else {
        std::path::PathBuf::from(arg)
    };

    if !path_buf.is_dir() {
        println!("cd: {}: No such file or directory", path_buf.display());
        return;
    }

    if let Err(e) = std::env::set_current_dir(&path_buf) {
        eprintln!("cd: {}", e);
    }
}

fn handle_echo(args: &[String]) -> String {
    format!("{}\n", args.join(" "))
}

fn handle_executable(cmd: &String, args: &[String]) -> String {
    let res = Command::new(cmd)
        .args(args)
        .output();

    let mut out: String = String::new();
    match res {
        Ok(output) => {
            if !output.stdout.is_empty() {
                out.push_str(&String::from_utf8_lossy(&output.stdout));
            }
            if !output.stderr.is_empty() {
                eprint!("{}", String::from_utf8_lossy(&output.stderr));
            }
        },
        Err(e) => {
            eprintln!("Error executing {}: {}", cmd, e);
        }
    }
    out
}

fn handle_pwd() -> String {
    match std::env::current_dir() {
        Ok(path) => format!("{}\n", path.display()),
        Err(e) => format!("Error getting current directory: {}\n", e),
    }
}

fn handle_type(args: &[String]) -> String {
    if args.is_empty() {
        return "type: missing argument".into();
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
    out
}

fn is_builtin(cmd: &str) -> bool {
    BUILTINS.contains(&cmd)
}

fn parse_cmd(tokens: Vec<String>) -> Option<ParsedCommand> {
    let mut iter: std::vec::IntoIter<String> = tokens.into_iter();
    let cmd: String = iter.next()?;
    let mut args: Vec<String> = Vec::new();
    let mut stdout_redirect: Option<String> = None;

    let mut tokens: std::iter::Peekable<std::vec::IntoIter<String>> = iter.peekable();
    while let Some(tok) = tokens.next() {
        if tok == ">" {
            stdout_redirect = tokens.next();
        } else {
            args.push(tok);
        }
    }
    Some(ParsedCommand { cmd, args, stdout_redirect })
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
                if in_token && current == "1" {
                    current.clear();
                } else if in_token {
                    tokens.push(std::mem::take(&mut current));
                }
                in_token = false;
                tokens.push(">".to_string());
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
