#[allow(unused_imports)]

mod builtins;
mod completion;
mod executor;
mod parser;
mod tokeniser;

use rustyline::{Editor, error::ReadlineError};

fn main() {
    let mut rl: Editor<completion::ShellHelper, rustyline::history::DefaultHistory> =
        Editor::new().expect("Failed to create Editor");
    rl.set_helper(Some(completion::ShellHelper));

    loop {
        match rl.readline("$ ") {
            Ok(input) => {
                let input: &str = input.trim();
                if input.is_empty() { continue; }

                let tokens: Vec<String> = tokeniser::tokenise(input);

                let Some(parsed) = parser::parse_cmd(tokens) else { continue };

                let (stdout, stderr) = match parsed.cmd.as_str() {
                    "exit" => {
                        let code = parsed.args.first()
                            .and_then(|s| s.parse::<i32>().ok())
                            .unwrap_or(0);
                        std::process::exit(code);
                    },
                    "cd" => builtins::handle_cd(&parsed.args),
                    "echo" => builtins::handle_echo(&parsed.args),
                    "pwd" => builtins::handle_pwd(),
                    "type" => builtins::handle_type(&parsed.args),
                    _ => {
                        if which::which(&parsed.cmd).is_ok() {
                            executor::handle_executable(&parsed.cmd, &parsed.args)
                        } else {
                            (String::new(), format!("{}: command not found\n", parsed.cmd))
                        }
                    }
                };

                executor::write_stream(stdout, parsed.stdout_redirect, parsed.stdout_append, false);
                executor::write_stream(stderr, parsed.stderr_redirect, parsed.stderr_append, true);
            },
            Err(ReadlineError::Interrupted) => continue,
            Err(ReadlineError::Eof) => break,
            Err(e) => {
                eprintln!("readline error: {}", e);
                break;
            }
        }
    }
}
