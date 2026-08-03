use std::fs::File;
use std::fs::OpenOptions;
use std::io::{Read, Write};
use std::process::{Child, Command, Stdio};
use std::thread;
use crate::builtins::{is_builtin, handle_cd, handle_complete, handle_echo, handle_history, handle_jobs, handle_pwd, handle_type};
use crate::parser::ParsedCommand;

pub fn execute_builtin(cmd: &str, args: &[String]) -> (String, String) {
    match cmd {
        "cd" => handle_cd(args),
        "complete" => handle_complete(args),
        "echo" => handle_echo(args),
        "history" => handle_history(args),
        "jobs" => handle_jobs(args),
        "pwd" => handle_pwd(),
        "type" => handle_type(args),
        _ => (String::new(), String::new()),
    }
}

enum StageInput {
    Terminal,
    Bytes(Vec<u8>),
    Child(std::process::ChildStdout),
}

pub fn handle_background(cmd: &str, args: &[String]) -> Option<(usize, u32)> {
    match Command::new(cmd).args(args).spawn() {
        Ok(child) => {
            let command_str = format!("{} {}", cmd, args.join(" "));
            Some(crate::jobs::add_job(child, command_str))
        }
        Err(e) => {
            eprint!("{}: {}", cmd, e);
            None
        }
    }
}

pub fn handle_executable(cmd: &String, args: &[String]) -> (String, String) {
    match Command::new(cmd).args(args).output() {
        Ok(output) => (
            String::from_utf8_lossy(&output.stdout).into_owned(),
            String::from_utf8_lossy(&output.stderr).into_owned(),
        ),
        Err(e) => (String::new(), format!("{}: {}\n", cmd, e)),
    }
}

fn open_redirect(path: &Option<String>, append: bool) -> Option<std::io::Result<std::fs::File>> {
    path.as_ref().map(|p| {
        if append {
            std::fs::OpenOptions::new().create(true).append(true).open(p)
        } else {
            std::fs::File::create(p)
        }
    })
}

pub fn run_pipeline(commands: Vec<ParsedCommand>) {
    let n: usize = commands.len();
    let mut children: Vec<Child> = Vec::new();
    let mut input: StageInput = StageInput::Terminal;

    for (i, cmd) in commands.into_iter().enumerate() {
        let is_last: bool = i == n - 1;

        if cmd.cmd == "exit" {
            let code: i32 = cmd.args.first()
                .and_then(|s| s.parse::<i32>().ok())
                .unwrap_or(0);
            std::process::exit(code);
        }

        if is_builtin(&cmd.cmd) {
            let current_input: StageInput = std::mem::replace(&mut input, StageInput::Terminal);

            let _consumed: Vec<u8> = match current_input {
                StageInput::Terminal => Vec::new(),
                StageInput::Bytes(b) => b,
                StageInput::Child(mut c) => {
                    let mut buf = Vec::new();
                    let _ = c.read_to_end(&mut buf);
                    buf
                }
            };
            let (stdout_text, stderr_text) = execute_builtin(&cmd.cmd, &cmd.args);

            write_stream(&stderr_text, &cmd.stderr_redirect, cmd.stderr_append, true);

            if is_last {
                write_stream(&stdout_text, &cmd.stdout_redirect, cmd.stdout_append, false);
            } else {
                input = StageInput::Bytes(stdout_text.into_bytes());
            }
        } else {
            let mut command: Command = Command::new(&cmd.cmd);
            command.args(&cmd.args);

            let current_input: StageInput = std::mem::replace(&mut input, StageInput::Terminal);
            let mut pending_bytes: Option<Vec<u8>> = None;

            match current_input {
                StageInput::Terminal => { command.stdin(Stdio::inherit()); }
                StageInput::Child(c) => { command.stdin(Stdio::from(c)); }
                StageInput::Bytes(b) => {
                    command.stdin(Stdio::piped());
                    pending_bytes = Some(b);
                }
            }

            if !is_last {
                command.stdout(Stdio::piped());
            } else {
                match open_redirect(&cmd.stdout_redirect, cmd.stdout_append) {
                    Some(Ok(file)) => { command.stdout(Stdio::from(file)); }
                    Some(Err(e)) => { eprintln!("Failed to open redirect: {}", e); return; }
                    None => { command.stdout(Stdio::inherit()); }
                }
            }

            match open_redirect(&cmd.stderr_redirect, cmd.stderr_append) {
                Some(Ok(file)) => { command.stderr(Stdio::from(file)); }
                Some(Err(e)) => { eprintln!("Failed to open redirect: {}", e); return; }
                None => { command.stderr(Stdio::inherit()); }
            }

            match command.spawn() {
                Ok(mut child) => {
                    if let Some(bytes) = pending_bytes {
                        if let Some(mut stdin) = child.stdin.take() {
                            thread::spawn(move || {
                                let _ = stdin.write_all(&bytes);
                            });
                        }
                    }
                    input = match child.stdout.take() {
                        Some(out) => StageInput::Child(out),
                        None => StageInput::Terminal,
                    };
                    children.push(child);
                }
                Err(e) => {
                    eprintln!("{}: {}", cmd.cmd, e);
                    return;
                }
            }
        }
    }

    for mut child in children {
        let _ = child.wait();
    }
}

pub fn write_stream(text: &str, redirect: &Option<String>, append: bool, is_stderr: bool) {
    match redirect {
        Some(path) => {
            let file_result = if append {
                OpenOptions::new().create(true).append(true).open(path)
            } else {
                File::create(path)
            };
            match file_result {
                Ok(mut file) => {
                    if !text.is_empty() {
                        if let Err(e) = file.write_all(text.as_bytes()) {
                            eprintln!("Failed to write to {}: {}", path, e);
                        }
                    }
                }
                Err(e) => eprintln!("Failed to open {}: {}", path, e),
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
