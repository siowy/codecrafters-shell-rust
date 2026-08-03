use std::fs::File;
use std::fs::OpenOptions;
use std::io::Write;
use std::process::Command;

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
