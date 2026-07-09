#[allow(unused_imports)]
use std::io::{self, Write};

use which::which;

const BUILTINS: &[&str] = &["echo", "exit", "type"];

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

        let mut parts: std::str::SplitWhitespace<'_> = input.split_whitespace();
        let cmd: &str = parts.next().unwrap();
        let args: Vec<&str> = parts.collect();

        match cmd {
            "exit" => break,
            "echo" => handle_echo(&args),
            "type" => handle_type(&args),
            _ => println!("{}: command not found", cmd),
        }
    }
}

fn handle_echo(args: &[&str]) {
    println!("{}", args.join(" "));
}

fn handle_type(args: &[&str]) {
    if args.is_empty() {
        println!("type: missing argument");
        return
    }

    for &cmd in args {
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
