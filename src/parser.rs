pub struct ParsedCommand {
    pub cmd: String,
    pub args: Vec<String>,
    pub stdout_redirect: Option<String>,
    pub stdout_append: bool,
    pub stderr_redirect: Option<String>,
    pub stderr_append: bool,
}

pub fn parse_cmd(tokens: Vec<String>) -> Option<ParsedCommand> {
    let mut iter: std::vec::IntoIter<String> = tokens.into_iter();
    let cmd: String = iter.next()?;
    let mut args: Vec<String> = Vec::new();
    let mut stdout_redirect: Option<String> = None;
    let mut stdout_append: bool = false;
    let mut stderr_redirect: Option<String> = None;
    let mut stderr_append: bool = false;

    let mut tokens: std::iter::Peekable<std::vec::IntoIter<String>> = iter.peekable();
    while let Some(tok) = tokens.next() {
        match tok.as_str() {
            ">" | "1>" => {
                stdout_redirect = tokens.next();
                stdout_append = false;
            }
            ">>" | "1>>" => {
                stdout_redirect = tokens.next();
                stdout_append = true;
            }
            "2>" => {
                stderr_redirect = tokens.next();
                stderr_append = false;
            }
            "2>>" => {
                stderr_redirect = tokens.next();
                stderr_append = true;
            }
            _ => args.push(tok),
        }
    }
    Some(ParsedCommand { cmd, args, stdout_redirect, stdout_append, stderr_redirect, stderr_append })
}

pub fn split_pipeline(tokens:Vec<String>) -> Vec<Vec<String>> {
    let mut segments: Vec<Vec<String>> = Vec::new();
    let mut current: Vec<String> = Vec::new();

    for tok in tokens {
        if tok == "|" {
            segments.push(std::mem::take(&mut current));
        } else {
            current.push(tok);
        }
    }
    
    segments.push(current);
    segments
}
