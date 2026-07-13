#[allow(unused_imports)]
use std::io::{self, Write};
use std::process::Command;

const BUILTINS: &[&str] = &["echo", "exit", "pwd", "type"];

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

        let mut parts: std::vec::IntoIter<String> = tokenise(input).into_iter();
        let cmd: String = match parts.next() {
            Some(c) => c,
            None => continue,
        };
        let args: Vec<String> = parts.collect();

        match cmd.as_str() {
            "exit" => break,
            "cd" => handle_cd(&args),
            "echo" => handle_echo(&args),
            "pwd" => handle_pwd(),
            "type" => handle_type(&args),
            _ => {
                if let Ok(_) = which::which(&cmd) {
                    handle_executable(&cmd, &args);
                } else {
                    println!("{}: command not found", cmd)
                }
            },
        }
    }
}

fn handle_cd(args: &[String]) {
    if args.is_empty() {
        println!("type: missing argument");
        return
    }

    for arg in args {
        let path_buf: std::path::PathBuf;

        if arg.starts_with("~") {
            match std::env::home_dir() {
                Some(home) => {
                    if arg == "~" {
                        path_buf = home;
                    } else if arg.starts_with("~/") {
                        path_buf = home.join(&arg[2..]);
                    } else {
                        path_buf = std::path::PathBuf::from(arg);
                    }
                }
                _ => {
                    eprintln!("Failed to obtain home directory");
                    return
                }
            }
        } else {
            path_buf = std::path::PathBuf::from(arg);
        }

        let path = path_buf.as_path();

        if !path.is_dir() {
            println!("cd: {}: No such file or directory", path.to_str().unwrap());
            return
        }

        match std::env::set_current_dir(path) {
            Ok(_) => return,
            Err(e) => eprintln!("Failed to change directory: {}", e),
        }
    }
}

fn handle_echo(args: &[String]) {
    println!("{}", args.join(" "));
}

fn handle_executable(cmd: &String, args: &[String]) {
    let output = Command::new(cmd)
        .args(args)
        .output();

    match output {
        Ok(output) => {
            if !output.stdout.is_empty() {
                print!("{}", String::from_utf8_lossy(&output.stdout));
            }
            if !output.stderr.is_empty() {
                eprint!("{}", String::from_utf8_lossy(&output.stderr));
            }
        },
        Err(e) => {
            eprintln!("Error executing {}: {}", cmd, e);
        }
    }
}

fn handle_pwd() {
    match std::env::current_dir() {
        Ok(path) => println!("{}", path.display()),
        Err(e) => eprintln!("Error getting current directory: {}", e),
    }
}

fn handle_type(args: &[String]) {
    if args.is_empty() {
        println!("type: missing argument");
        return
    }

    for cmd in args {
        if is_builtin(cmd) {
            println!("{} is a shell builtin", cmd);
        } else if let Ok(path) = which::which(cmd) {
            println!("{} is {}", cmd, path.display());
        } else {
            println!("{}: not found", cmd);
        }
    }
}

fn is_builtin(cmd: &str) -> bool {
    BUILTINS.contains(&cmd)
}

fn tokenise(input: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut current: String = String::new();
    let mut in_single_quotes: bool = false;
    let mut in_token: bool = false;

    for c in input.chars() {
        match c {
            '\'' if !in_single_quotes => {
                in_single_quotes = true;
                in_token = true;
            }

            '\'' if in_single_quotes => {
                in_single_quotes = false;
            }

            c if c.is_whitespace() && !in_single_quotes => {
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
