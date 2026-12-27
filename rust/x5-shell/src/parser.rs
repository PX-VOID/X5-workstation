//! Parser for the X5 shell.

use crate::lexer::{lex, LexError, Op, RedirToken, Token};

#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    Simple(SimpleCommand),
    Pipeline {
        negated: bool,
        stages: Vec<Command>,
    },
    AndOr {
        first: Box<Command>,
        rest: Vec<(AndOrOp, Command)>,
    },
    List(Vec<ListEntry>),
    If {
        branches: Vec<(Command, Command)>,
        else_branch: Option<Box<Command>>,
    },
    While {
        until: bool,
        condition: Box<Command>,
        body: Box<Command>,
    },
    For {
        var: String,
        words: Option<Vec<String>>,
        body: Box<Command>,
    },
    Group {
        subshell: bool,
        body: Box<Command>,
    },
    Redirected {
        command: Box<Command>,
        redirects: Vec<Redirect>,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct ListEntry {
    pub command: Command,
    pub background: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AndOrOp {
    And,
    Or,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SimpleCommand {
    pub assignments: Vec<(String, String)>,
    pub words: Vec<String>,
    pub redirects: Vec<Redirect>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Redirect {
    In { fd: i32, target: String },
    Out { fd: i32, target: String, append: bool },
    Dup { fd: i32, target: i32 },
}

#[derive(Debug, Clone, PartialEq)]
pub enum ParseError {
    Incomplete,
    Syntax(String),
}

impl From<LexError> for ParseError {
    fn from(e: LexError) -> Self {
        match e {
            LexError::Incomplete => ParseError::Incomplete,
            LexError::Syntax(s) => ParseError::Syntax(s),
        }
    }
}

pub fn parse(src: &str) -> Result<Command, ParseError> {
    let tokens = lex(src)?;
    let mut p = Parser { tokens, pos: 0 };
    p.skip_newlines();
    if p.done() {
        return Ok(Command::Simple(SimpleCommand {
            assignments: Vec::new(),
            words: Vec::new(),
            redirects: Vec::new(),
        }));
    }
    let cmd = p.parse_list(&[], false)?;
    p.skip_newlines();
    if !p.done() {
        return Err(ParseError::Syntax(format!(
            "unexpected token: {:?}",
            p.peek()
        )));
    }
    Ok(cmd)
}

pub fn parse_script(src: &str) -> Result<Command, ParseError> {
    parse(src)
}

struct Parser {
    tokens: Vec<Token>,
    pos: usize,
}

impl Parser {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.pos)
    }

    fn peek_at(&self, off: usize) -> Option<&Token> {
        self.tokens.get(self.pos + off)
    }

    fn next(&mut self) -> Option<Token> {
        let t = self.tokens.get(self.pos).cloned();
        if t.is_some() {
            self.pos += 1;
        }
        t
    }

    fn done(&self) -> bool {
        self.pos >= self.tokens.len()
    }

    fn skip_newlines(&mut self) {
        while matches!(self.peek(), Some(Token::Newline)) {
            self.pos += 1;
        }
    }

    fn at_keyword(&self, kw: &str) -> bool {
        matches!(self.peek(), Some(Token::Word(w)) if w == kw)
    }

    fn at_stop(&self, stop_words: &[&str], stop_rparen: bool) -> bool {
        match self.peek() {
            Some(Token::Word(w)) if stop_words.contains(&w.as_str()) => true,
            Some(Token::Op(Op::RParen)) if stop_rparen => true,
            None => true,
            _ => false,
        }
    }

    fn expect_keyword(&mut self, kw: &str) -> Result<(), ParseError> {
        match self.peek() {
            Some(Token::Word(w)) if w == kw => {
                self.pos += 1;
                Ok(())
            }
            None => Err(ParseError::Incomplete),
            Some(Token::Word(w)) => Err(ParseError::Syntax(format!(
                "expected '{}', found '{}'",
                kw, w
            ))),
            Some(other) => Err(ParseError::Syntax(format!(
                "expected '{}', found {:?}",
                kw, other
            ))),
        }
    }

    fn parse_list(
        &mut self,
        stop_words: &[&str],
        stop_rparen: bool,
    ) -> Result<Command, ParseError> {
        let mut entries: Vec<ListEntry> = Vec::new();
        self.skip_newlines();
        while !self.done() && !self.at_stop(stop_words, stop_rparen) {
            let cmd = self.parse_and_or()?;
            let mut background = false;
            match self.peek() {
                Some(Token::Op(Op::Semi)) => {
                    self.pos += 1;
                }
                Some(Token::Op(Op::Amp)) => {
                    self.pos += 1;
                    background = true;
                }
                Some(Token::Newline) => {}
                None => {}
                Some(Token::Op(Op::RParen)) if stop_rparen => {}
                Some(Token::Word(w)) if stop_words.contains(&w.as_str()) => {}
                Some(other) => {
                    return Err(ParseError::Syntax(format!(
                        "unexpected token after command: {:?}",
                        other
                    )));
                }
            }
            entries.push(ListEntry {
                command: cmd,
                background,
            });
            self.skip_newlines();
        }
        if entries.is_empty() {
            Ok(Command::Simple(SimpleCommand {
                assignments: Vec::new(),
                words: Vec::new(),
                redirects: Vec::new(),
            }))
        } else if entries.len() == 1 && !entries[0].background {
            Ok(entries.remove(0).command)
        } else {
            Ok(Command::List(entries))
        }
    }

    fn parse_and_or(&mut self) -> Result<Command, ParseError> {
        let first = self.parse_pipeline()?;
        let mut rest: Vec<(AndOrOp, Command)> = Vec::new();
        loop {
            let op = match self.peek() {
                Some(Token::Op(Op::And)) => AndOrOp::And,
                Some(Token::Op(Op::Or)) => AndOrOp::Or,
                _ => break,
            };
            self.pos += 1;
            self.skip_newlines();
            if self.done() {
                return Err(ParseError::Incomplete);
            }
            let rhs = self.parse_pipeline()?;
            rest.push((op, rhs));
        }
        if rest.is_empty() {
            Ok(first)
        } else {
            Ok(Command::AndOr {
                first: Box::new(first),
                rest,
            })
        }
    }

    fn parse_pipeline(&mut self) -> Result<Command, ParseError> {
        let mut negated = false;
        if self.at_keyword("!") {
            self.pos += 1;
            negated = true;
        }
        let first = self.parse_command()?;
        let mut stages = vec![first];
        while matches!(self.peek(), Some(Token::Op(Op::Pipe))) {
            self.pos += 1;
            self.skip_newlines();
            if self.done() {
                return Err(ParseError::Incomplete);
            }
            stages.push(self.parse_command()?);
        }
        if stages.len() == 1 && !negated {
            Ok(stages.remove(0))
        } else {
            Ok(Command::Pipeline { negated, stages })
        }
    }

    fn parse_command(&mut self) -> Result<Command, ParseError> {
        if self.done() {
            return Err(ParseError::Incomplete);
        }
        if self.at_keyword("if") {
            let c = self.parse_if()?;
            return self.parse_trailing_redirects(c);
        }
        if self.at_keyword("while") {
            let c = self.parse_while(false)?;
            return self.parse_trailing_redirects(c);
        }
        if self.at_keyword("until") {
            let c = self.parse_while(true)?;
            return self.parse_trailing_redirects(c);
        }
        if self.at_keyword("for") {
            let c = self.parse_for()?;
            return self.parse_trailing_redirects(c);
        }
        if self.at_keyword("{") {
            self.pos += 1;
            let body = self.parse_list(&["}"], false)?;
            self.skip_newlines();
            self.expect_keyword("}")?;
            let c = Command::Group {
                subshell: false,
                body: Box::new(body),
            };
            return self.parse_trailing_redirects(c);
        }
        if matches!(self.peek(), Some(Token::Op(Op::LParen))) {
            self.pos += 1;
            let body = self.parse_list(&[], true)?;
            self.skip_newlines();
            match self.peek() {
                Some(Token::Op(Op::RParen)) => {
                    self.pos += 1;
                }
                None => return Err(ParseError::Incomplete),
                Some(other) => {
                    return Err(ParseError::Syntax(format!(
                        "expected ')', found {:?}",
                        other
                    )));
                }
            }
            let c = Command::Group {
                subshell: true,
                body: Box::new(body),
            };
            return self.parse_trailing_redirects(c);
        }
        self.parse_simple()
    }

    fn parse_trailing_redirects(&mut self, cmd: Command) -> Result<Command, ParseError> {
        let redirects = self.parse_redirects()?;
        if redirects.is_empty() {
            Ok(cmd)
        } else {
            Ok(Command::Redirected {
                command: Box::new(cmd),
                redirects,
            })
        }
    }

    fn parse_redirects(&mut self) -> Result<Vec<Redirect>, ParseError> {
        let mut redirects = Vec::new();
        loop {
            match self.peek().cloned() {
                Some(Token::Op(Op::Redir { fd, kind })) => {
                    self.pos += 1;
                    match kind {
                        RedirToken::Dup(target) => {
                            redirects.push(Redirect::Dup { fd, target });
                        }
                        RedirToken::In => {
                            let target = self.expect_word_for_redirect()?;
                            redirects.push(Redirect::In { fd, target });
                        }
                        RedirToken::Out => {
                            let target = self.expect_word_for_redirect()?;
                            redirects.push(Redirect::Out {
                                fd,
                                target,
                                append: false,
                            });
                        }
                        RedirToken::Append => {
                            let target = self.expect_word_for_redirect()?;
                            redirects.push(Redirect::Out {
                                fd,
                                target,
                                append: true,
                            });
                        }
                    }
                }
                _ => break,
            }
        }
        Ok(redirects)
    }

    fn expect_word_for_redirect(&mut self) -> Result<String, ParseError> {
        match self.peek() {
            None => Err(ParseError::Incomplete),
            Some(Token::Word(w)) => {
                let w = w.clone();
                self.pos += 1;
                Ok(w)
            }
            Some(other) => Err(ParseError::Syntax(format!(
                "expected file name after redirection, found {:?}",
                other
            ))),
        }
    }

    fn parse_if(&mut self) -> Result<Command, ParseError> {
        self.expect_keyword("if")?;
        let mut branches = Vec::new();
        let cond = self.parse_list(&["then"], false)?;
        self.skip_newlines();
        self.expect_keyword("then")?;
        let body = self.parse_list(&["elif", "else", "fi"], false)?;
        branches.push((cond, body));
        loop {
            self.skip_newlines();
            if self.at_keyword("elif") {
                self.pos += 1;
                let cond = self.parse_list(&["then"], false)?;
                self.skip_newlines();
                self.expect_keyword("then")?;
                let body = self.parse_list(&["elif", "else", "fi"], false)?;
                branches.push((cond, body));
            } else if self.at_keyword("else") {
                self.pos += 1;
                let else_body = self.parse_list(&["fi"], false)?;
                self.skip_newlines();
                self.expect_keyword("fi")?;
                return Ok(Command::If {
                    branches,
                    else_branch: Some(Box::new(else_body)),
                });
            } else {
                self.expect_keyword("fi")?;
                return Ok(Command::If {
                    branches,
                    else_branch: None,
                });
            }
        }
    }

    fn parse_while(&mut self, until: bool) -> Result<Command, ParseError> {
        self.pos += 1; // while / until
        let condition = self.parse_list(&["do"], false)?;
        self.skip_newlines();
        self.expect_keyword("do")?;
        let body = self.parse_list(&["done"], false)?;
        self.skip_newlines();
        self.expect_keyword("done")?;
        Ok(Command::While {
            until,
            condition: Box::new(condition),
            body: Box::new(body),
        })
    }

    fn parse_for(&mut self) -> Result<Command, ParseError> {
        self.expect_keyword("for")?;
        let var = match self.peek() {
            Some(Token::Word(w)) => {
                let w = w.clone();
                self.pos += 1;
                w
            }
            None => return Err(ParseError::Incomplete),
            Some(other) => {
                return Err(ParseError::Syntax(format!(
                    "expected variable name after 'for', found {:?}",
                    other
                )));
            }
        };
        self.skip_newlines();
        let mut words: Option<Vec<String>> = None;
        if self.at_keyword("in") {
            self.pos += 1;
            let mut list = Vec::new();
            loop {
                match self.peek() {
                    Some(Token::Word(w)) if w == "do" => break,
                    Some(Token::Word(w)) => {
                        list.push(w.clone());
                        self.pos += 1;
                    }
                    Some(Token::Op(Op::Semi)) | Some(Token::Newline) | None => break,
                    Some(other) => {
                        return Err(ParseError::Syntax(format!(
                            "unexpected token in 'for' word list: {:?}",
                            other
                        )));
                    }
                }
            }
            words = Some(list);
        }
        if matches!(self.peek(), Some(Token::Op(Op::Semi))) {
            self.pos += 1;
        }
        self.skip_newlines();
        self.expect_keyword("do")?;
        let body = self.parse_list(&["done"], false)?;
        self.skip_newlines();
        self.expect_keyword("done")?;
        Ok(Command::For {
            var,
            words,
            body: Box::new(body),
        })
    }

    fn parse_simple(&mut self) -> Result<Command, ParseError> {
        let mut assignments: Vec<(String, String)> = Vec::new();
        let mut words: Vec<String> = Vec::new();
        let mut redirects: Vec<Redirect> = Vec::new();

        loop {
            match self.peek().cloned() {
                Some(Token::Op(Op::Redir { fd, kind })) => {
                    self.pos += 1;
                    match kind {
                        RedirToken::Dup(target) => {
                            redirects.push(Redirect::Dup { fd, target });
                        }
                        RedirToken::In => {
                            let target = self.expect_word_for_redirect()?;
                            redirects.push(Redirect::In { fd, target });
                        }
                        RedirToken::Out => {
                            let target = self.expect_word_for_redirect()?;
                            redirects.push(Redirect::Out {
                                fd,
                                target,
                                append: false,
                            });
                        }
                        RedirToken::Append => {
                            let target = self.expect_word_for_redirect()?;
                            redirects.push(Redirect::Out {
                                fd,
                                target,
                                append: true,
                            });
                        }
                    }
                }
                Some(Token::Word(w)) => {
                    if words.is_empty() {
                        if let Some((name, value)) = split_assignment(&w) {
                            self.pos += 1;
                            assignments.push((name, value));
                            continue;
                        }
                    }
                    self.pos += 1;
                    words.push(w);
                }
                _ => break,
            }
        }

        if assignments.is_empty() && words.is_empty() && redirects.is_empty() {
            match self.peek() {
                None => Err(ParseError::Incomplete),
                Some(other) => Err(ParseError::Syntax(format!(
                    "unexpected token: {:?}",
                    other
                ))),
            }
        } else {
            Ok(Command::Simple(SimpleCommand {
                assignments,
                words,
                redirects,
            }))
        }
    }
}

pub fn is_name(s: &str) -> bool {
    let mut chars = s.chars();
    match chars.next() {
        Some(c) if c.is_ascii_alphabetic() || c == '_' => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn split_assignment(word: &str) -> Option<(String, String)> {
    // Only inspect raw text up to the first '='. Reject quotes in the name part.
    let eq = word.find('=')?;
    let name = &word[..eq];
    if !is_name(name) {
        return None;
    }
    Some((name.to_string(), word[eq + 1..].to_string()))
}

#[allow(dead_code)]
fn _peek_at_used(p: &Parser) -> Option<&Token> {
    p.peek_at(0)
}
