#[allow(unused_imports)]

mod builtins;
mod completion;
mod completions_registry;
mod executor;
mod history;
mod jobs;
mod parser;
mod tokeniser;
mod variables;

use std::io::Write;

use rustyline::{Editor, error::ReadlineError};

fn main() {
    let config = rustyline::Config::builder()
        .completion_type(rustyline::CompletionType::List)
        .completion_show_all_if_ambiguous(false)
        .bell_style(rustyline::config::BellStyle::Audible)
        .auto_add_history(false)
        .build();

    let mut rl: Editor<completion::ShellHelper, rustyline::history::DefaultHistory> =
        Editor::with_config(config).expect("failed to create Editor");
    rl.set_helper(Some(completion::ShellHelper::new()));

    if let Ok(histfile) = std::env::var("HISTFILE") {
        if let Err(e) = history::load_from_file(&histfile) {
            if e.kind() != std::io::ErrorKind::NotFound {
                eprintln!("history: {}: {}", histfile, e);
            }
        }
        for cmd in history::all_entries() {
            let _ = rl.add_history_entry(&cmd);
        }
    }

    loop {
        let done_output = jobs::reap_completed();
        if !done_output.is_empty() {
            print!("{}", done_output);
            std::io::stdout().flush().unwrap();
        }

        let input = match rl.readline("$ ") {
            Ok(line) => line,
            Err(ReadlineError::Interrupted) => continue,
            Err(ReadlineError::Eof) => { crate::history::save_histfile_on_exit(); break; },
            Err(e) => {
                eprintln!("readline error: {}", e);
                break;
            },
        };

        let input: &str = input.trim();
        if input.is_empty() { continue; }

        history::add(input);
        let _ = rl.add_history_entry(input);

        let mut tokens: Vec<String> = tokeniser::tokenise(input);

        let is_background: bool = matches!(tokens.last(), Some(t) if t == "&");
        if is_background { tokens.pop(); }

        let segments: Vec<Vec<String>> = parser::split_pipeline(tokens);

        if segments.len() > 1 {
            let parsed_segments: Vec<parser::ParsedCommand> = segments.into_iter().filter_map(parser::parse_cmd).collect();
            if is_background {
                eprintln!("background pipelines are not yet supported");
            } else {
                executor::run_pipeline(parsed_segments);
            }
            continue;
        }

        let Some(parsed) = parser::parse_cmd(segments.into_iter().next().unwrap()) else { continue };

        if is_background {
            if which::which(&parsed.cmd).is_ok() {
                if let Some((job_id, pid)) = executor::handle_background(&parsed.cmd, &parsed.args) {
                    println!("[{}] {}", job_id, pid);
                }
            } else {
                eprintln!("{}: command not found", parsed.cmd);
            }
            continue;
        }

        let (stdout, stderr) = match parsed.cmd.as_str() {
            "exit" => {
                let code = parsed.args.first()
                    .and_then(|s| s.parse::<i32>().ok())
                    .unwrap_or(0);
                crate::history::save_histfile_on_exit();
                std::process::exit(code);
            },
            _ if builtins::is_builtin(&parsed.cmd) => executor::execute_builtin(&parsed.cmd, &parsed.args),
            _ => {
                if which::which(&parsed.cmd).is_ok() {
                    executor::handle_executable(&parsed.cmd, &parsed.args)
                } else {
                    (String::new(), format!("{}: command not found\n", parsed.cmd))
                }
            }
        };

        executor::write_stream(&stdout, &parsed.stdout_redirect, parsed.stdout_append, false);
        executor::write_stream(&stderr, &parsed.stderr_redirect, parsed.stderr_append, true);
    }
}
