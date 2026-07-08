#[allow(unused_imports)]
use std::io::{self, Write};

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
            _ => println!("{}: command not found", cmd),
        }
    }
}

fn handle_echo(args: &[&str]) {
    println!("{}", args.join(" "));
}
