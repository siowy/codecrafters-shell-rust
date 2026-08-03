use std::fs::File;
use std::fs::OpenOptions;
use std::process::{Command, Stdio};
use std::io::Write;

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

pub fn run_pipeline(commands: Vec<super::parser::ParsedCommand>) {
    let n: usize = commands.len();
    let mut children: Vec<std::process::Child> = Vec::with_capacity(n);
    let mut prev_stdout: Option<std::process::ChildStdout> = None;

    for (i, cmd) in commands.into_iter().enumerate() {
        let is_last: bool = i == n - 1;

        let mut command = Command::new(&cmd.cmd);
        command.args(&cmd.args);

        match prev_stdout.take() {
            Some(stdout) => { command.stdin(Stdio::from(stdout)); }
            None => { command.stdin(Stdio::inherit()); }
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

        match open_redirect(&cmd.stdout_redirect, cmd.stdout_append) {
            Some(Ok(file)) => { command.stderr(Stdio::from(file)); }
            Some(Err(e)) => { eprintln!("Failed to open redirect: {}", e); return; }
            None => { command.stderr(Stdio::inherit()); }
        }

        match command.spawn() {
            Ok(mut child) => {
                prev_stdout = child.stdout.take();
                children.push(child);
            }
            Err(e) => {
                eprintln!("{}: {}", cmd.cmd, e);
                return;
            }
        }
    }

    for mut child in children {
        let _ = child.wait();
    }
}

pub fn write_stream(text: String, redirect: Option<String>, append: bool, is_stderr: bool) {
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
