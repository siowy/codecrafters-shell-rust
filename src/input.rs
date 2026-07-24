use crossterm::event::{self, Event, KeyCode, KeyModifiers};
use crossterm::terminal::{enable_raw_mode, disable_raw_mode};
use std::io::{self, Write};

use super::builtins::BUILTINS;

use std::fs::OpenOptions;
use std::io::Write as _;

fn debug_log(msg: &str) {
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open("/tmp/shell_debug.log") {
        let _ = writeln!(f, "{}", msg);
    }
}

/// Returns None on Ctrl+D (EOF) with an empty buffer, Some(line) otherwise.
pub fn read_line(prompt: &str) -> Option<String> {
    enable_raw_mode().expect("failed to enable raw mode");

    print!("{}", prompt);
    io::stdout().flush().unwrap();

    let mut buffer = String::new();
    let result = loop {
        let event = event::read().expect("failed to read event");
        debug_log(&format!("{:?}", event));

        if let Event::Key(key_event) = event {
            // Only react to key presses, not releases (Windows sends both)
            if key_event.kind != crossterm::event::KeyEventKind::Press {
                continue;
            }

            match key_event.code {
                KeyCode::Enter => {
                    print!("\r\n");
                    io::stdout().flush().unwrap();
                    break Some(buffer);
                }

                KeyCode::Char('c') if key_event.modifiers.contains(KeyModifiers::CONTROL) => {
                    print!("^C\r\n");
                    io::stdout().flush().unwrap();
                    break Some(String::new()); // treat like an empty line, loop continues in main
                }

                KeyCode::Char('d') if key_event.modifiers.contains(KeyModifiers::CONTROL) => {
                    if buffer.is_empty() {
                        print!("\r\n");
                        io::stdout().flush().unwrap();
                        break None; // signal EOF
                    }
                }

                KeyCode::Char(c) => {
                    buffer.push(c);
                    print!("{}", c);
                    io::stdout().flush().unwrap();
                }

                KeyCode::Backspace => {
                    if buffer.pop().is_some() {
                        print!("\u{8} \u{8}"); // move back, overwrite with space, move back again
                        io::stdout().flush().unwrap();
                    }
                }

                KeyCode::Tab => {
                    handle_tab(&mut buffer);
                }

                _ => {}
            }
        }
    };

    disable_raw_mode().expect("failed to disable raw mode");
    result
}

fn handle_tab(buffer: &mut String) {
    let matches: Vec<&&str> = BUILTINS
        .iter()
        .filter(|b| b.starts_with(buffer.as_str()))
        .collect();

    match matches.as_slice() {
        [single] => {
            let completion = format!("{} ", single);
            let to_print = &completion[buffer.len()..];
            print!("{}", to_print);
            io::stdout().flush().unwrap();
            *buffer = completion;
        }
        [] => {
            print!("\u{7}"); // bell — no match
            io::stdout().flush().unwrap();
        }
        _ => {
            // multiple matches — later stages will want to list them;
            // for now, just ring the bell too
            print!("\u{7}");
            io::stdout().flush().unwrap();
        }
    }
}