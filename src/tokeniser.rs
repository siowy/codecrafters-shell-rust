#[derive(PartialEq)]
enum QuoteState {
    None,
    Single,
    Double,
}

pub fn tokenise(input: &str) -> Vec<String> {
    let mut tokens: Vec<String> = Vec::new();
    let mut current: String = String::new();
    let mut quote_state: QuoteState = QuoteState::None;
    let mut in_token: bool = false;

    let mut chars: std::iter::Peekable<std::str::Chars<'_>> = input.chars().peekable();

    while let Some(c) = chars.next() {
        match c {
            '\\' if quote_state == QuoteState::None => {
                if let Some(next_c) = chars.next() {
                    current.push(next_c);
                    in_token = true;
                }
            }

            '\\' if quote_state == QuoteState::Double => {
                match chars.peek() {
                    Some('"') | Some('\\') => {
                        current.push(chars.next().unwrap());
                    }
                    _ => {
                        current.push('\\');
                    }
                }
                in_token = true;
            }

            '\'' if quote_state == QuoteState::None => {
                quote_state = QuoteState::Single;
                in_token = true;
            }

            '\'' if quote_state == QuoteState::Single => {
                quote_state = QuoteState::None;
            }

            '"' if quote_state == QuoteState::None => {
                quote_state = QuoteState::Double;
                in_token = true;
            }

            '"' if quote_state == QuoteState::Double => {
                quote_state = QuoteState::None;
            }

            '>' if quote_state == QuoteState::None => {
                let is_append = chars.peek() == Some(&'>');
                
                if is_append {
                    chars.next();
                }

                let fd_prefix: Option<String> = if in_token && (current == "1" || current == "2") {
                    let prefix: String = current.clone();
                    current.clear();
                    in_token = false;
                    Some(prefix)
                } else {
                    None
                };
                
                if in_token {
                    tokens.push(std::mem::take(&mut current));
                    in_token = false;
                }

                let op = match (fd_prefix.as_deref(), is_append) {
                    (Some("2"), true) => "2>>",
                    (Some("2"), false) => "2>",
                    (Some("1"), true) => "1>>",
                    (_, true) => ">>",
                    (_, false) => ">",
                };

                tokens.push(op.to_string());
            }

            '|' if quote_state == QuoteState::None => {
                if in_token {
                    tokens.push(std::mem::take(&mut current));
                    in_token = false;
                }
                tokens.push("|".to_string());
            }

            '&' if quote_state == QuoteState::None => {
                if in_token {
                    tokens.push(std::mem::take(&mut current));
                    in_token = false;
                }
                tokens.push("&".to_string());
            }

            '$' if quote_state != QuoteState::Single => {
                let mut name = String::new();
                if chars.peek() == Some(&'{') {
                    chars.next();

                    while let Some(&c) = chars.peek() {
                        if c == '}' {
                            chars.next();
                            break;
                        }
                        name.push(c);
                        chars.next();
                    }

                    let value = crate::variables::get(&name).unwrap_or_default();
                    if !value.is_empty() {
                        current.push_str(&value);
                        in_token = true;
                    }
                } else {
                    if let Some(&c) = chars.peek() {
                        if c.is_ascii_alphabetic() || c == '_' {
                            name.push(c);
                            chars.next();
                        }
                    }

                    while let Some(&c) = chars.peek() {
                        if c.is_ascii_alphanumeric() || c == '_' {
                            name.push(c);
                            chars.next();
                        } else {
                            break;
                        }
                    }

                    if name.is_empty() {
                        current.push('$');
                        in_token = true;
                    } else {
                        let value = crate::variables::get(&name).unwrap_or_default();
                        if !value.is_empty() {
                            current.push_str(&value);
                            in_token = true;
                        }
                    }
                }
            }

            c if c.is_whitespace() && quote_state == QuoteState::None => {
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
