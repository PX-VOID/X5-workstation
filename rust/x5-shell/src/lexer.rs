//! POSIX-style shell lexer for X5.

#[derive(Debug, Clone, PartialEq)]
pub enum Token {
    Word(String),
    Op(Op),
    Newline,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Op {
    Pipe,
    And,
    Or,
    Semi,
    Amp,
    LParen,
    RParen,
    Redir { fd: i32, kind: RedirToken },
}

#[derive(Debug, Clone, PartialEq)]
pub enum RedirToken {
    In,
    Out,
    Append,
    Dup(i32),
}

#[derive(Debug, Clone, PartialEq)]
pub enum LexError {
    Incomplete,
    Syntax(String),
}

pub fn lex(src: &str) -> Result<Vec<Token>, LexError> {
    let chars: Vec<char> = src.chars().collect();
    let mut i = 0usize;
    let mut out: Vec<Token> = Vec::new();

    while i < chars.len() {
        let c = chars[i];
        match c {
            ' ' | '\t' | '\r' => {
                i += 1;
            }
            '\n' => {
                out.push(Token::Newline);
                i += 1;
            }
            '#' => {
                // Comment to end of line (only reached at token boundary).
                while i < chars.len() && chars[i] != '\n' {
                    i += 1;
                }
            }
            '|' => {
                if i + 1 < chars.len() && chars[i + 1] == '|' {
                    out.push(Token::Op(Op::Or));
                    i += 2;
                } else {
                    out.push(Token::Op(Op::Pipe));
                    i += 1;
                }
            }
            '&' => {
                if i + 1 < chars.len() && chars[i + 1] == '&' {
                    out.push(Token::Op(Op::And));
                    i += 2;
                } else {
                    out.push(Token::Op(Op::Amp));
                    i += 1;
                }
            }
            ';' => {
                out.push(Token::Op(Op::Semi));
                i += 1;
            }
            '(' => {
                out.push(Token::Op(Op::LParen));
                i += 1;
            }
            ')' => {
                out.push(Token::Op(Op::RParen));
                i += 1;
            }
            '<' | '>' => {
                let (op, next) = parse_redir(&chars, i, None)?;
                out.push(Token::Op(op));
                i = next;
            }
            '0'..='9' => {
                // Might be an fd redirection like 2>file; otherwise part of a word.
                let start = i;
                let mut j = i;
                while j < chars.len() && chars[j].is_ascii_digit() {
                    j += 1;
                }
                if j < chars.len() && (chars[j] == '<' || chars[j] == '>') {
                    let fd_str: String = chars[start..j].iter().collect();
                    let fd: i32 = fd_str.parse().unwrap_or(1);
                    let (op, next) = parse_redir(&chars, j, Some(fd))?;
                    out.push(Token::Op(op));
                    i = next;
                } else {
                    let (word, next) = scan_word(&chars, i)?;
                    out.push(Token::Word(word));
                    i = next;
                }
            }
            _ => {
                let (word, next) = scan_word(&chars, i)?;
                out.push(Token::Word(word));
                i = next;
            }
        }
    }
    Ok(out)
}

fn parse_redir(chars: &[char], start: usize, fd: Option<i32>) -> Result<(Op, usize), LexError> {
    let c = chars[start];
    let mut i = start + 1;
    if c == '<' {
        if i < chars.len() && chars[i] == '<' {
            return Err(LexError::Syntax(
                "here-documents (<<) are not supported".to_string(),
            ));
        }
        return Ok((
            Op::Redir {
                fd: fd.unwrap_or(0),
                kind: RedirToken::In,
            },
            i,
        ));
    }
    // c == '>'
    if i < chars.len() && chars[i] == '>' {
        i += 1;
        return Ok((
            Op::Redir {
                fd: fd.unwrap_or(1),
                kind: RedirToken::Append,
            },
            i,
        ));
    }
    if i < chars.len() && chars[i] == '&' {
        i += 1;
        let mut target: i32 = 1;
        if i < chars.len() && chars[i].is_ascii_digit() {
            let s = i;
            while i < chars.len() && chars[i].is_ascii_digit() {
                i += 1;
            }
            let t: String = chars[s..i].iter().collect();
            target = t.parse().unwrap_or(1);
        } else if i < chars.len() && chars[i] == '-' {
            target = -1; // close
            i += 1;
        }
        return Ok((
            Op::Redir {
                fd: fd.unwrap_or(1),
                kind: RedirToken::Dup(target),
            },
            i,
        ));
    }
    Ok((
        Op::Redir {
            fd: fd.unwrap_or(1),
            kind: RedirToken::Out,
        },
        i,
    ))
}

fn is_op_char(c: char) -> bool {
    matches!(c, '|' | '&' | ';' | '<' | '>' | '(' | ')')
}

fn scan_word(chars: &[char], start: usize) -> Result<(String, usize), LexError> {
    let mut i = start;
    let mut word = String::new();
    while i < chars.len() {
        let c = chars[i];
        if c == ' ' || c == '\t' || c == '\n' || c == '\r' || is_op_char(c) {
            break;
        }
        if c == '$' && i + 1 < chars.len() && chars[i + 1] == '(' {
            i = scan_dollar_paren(chars, i, &mut word)?;
            continue;
        }
        match c {
            '\'' => {
                word.push('\'');
                i += 1;
                let mut closed = false;
                while i < chars.len() {
                    let ch = chars[i];
                    word.push(ch);
                    i += 1;
                    if ch == '\'' {
                        closed = true;
                        break;
                    }
                }
                if !closed {
                    return Err(LexError::Incomplete);
                }
            }
            '"' => {
                word.push('"');
                i += 1;
                let mut closed = false;
                while i < chars.len() {
                    let ch = chars[i];
                    if ch == '$' && i + 1 < chars.len() && chars[i + 1] == '(' {
                        i = scan_dollar_paren(chars, i, &mut word)?;
                        continue;
                    }
                    if ch == '\\' {
                        word.push(ch);
                        i += 1;
                        if i < chars.len() {
                            word.push(chars[i]);
                            i += 1;
                        } else {
                            return Err(LexError::Incomplete);
                        }
                    } else {
                        word.push(ch);
                        i += 1;
                        if ch == '"' {
                            closed = true;
                            break;
                        }
                    }
                }
                if !closed {
                    return Err(LexError::Incomplete);
                }
            }
            '\\' => {
                i += 1;
                if i >= chars.len() {
                    return Err(LexError::Incomplete);
                }
                let next = chars[i];
                if next == '\n' {
                    // Line continuation.
                    i += 1;
                } else {
                    word.push('\\');
                    word.push(next);
                    i += 1;
                }
            }
            _ => {
                word.push(c);
                i += 1;
            }
        }
    }
    Ok((word, i))
}

/// Consume a $( ... ) substitution (including nested parentheses and quotes)
/// and append it to the current word. `start` points at '$'.
fn scan_dollar_paren(chars: &[char], start: usize, word: &mut String) -> Result<usize, LexError> {
    let mut i = start;
    word.push('$');
    word.push('(');
    i += 2;
    let mut depth = 1i32;
    let mut quote: Option<char> = None;
    while i < chars.len() && depth > 0 {
        let ch = chars[i];
        word.push(ch);
        i += 1;
        if let Some(q) = quote {
            if ch == '\\' && q == '"' && i < chars.len() {
                word.push(chars[i]);
                i += 1;
            } else if ch == q {
                quote = None;
            }
        } else {
            match ch {
                '\'' | '"' => quote = Some(ch),
                '\\' => {
                    if i < chars.len() {
                        word.push(chars[i]);
                        i += 1;
                    }
                }
                '(' => depth += 1,
                ')' => depth -= 1,
                _ => {}
            }
        }
    }
    if depth > 0 {
        return Err(LexError::Incomplete);
    }
    Ok(i)
}
