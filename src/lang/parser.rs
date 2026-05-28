use std::iter::Peekable;
use std::str::CharIndices;

#[derive(Debug, Copy, Clone)]
pub struct Span {
    start: usize,
    end: usize,
}

impl Span {
    fn new(start: usize, end: usize) -> Self {
        Span { start, end }
    }

    fn merge(&self, other: Span) -> Self {
        Span {
            start: self.start.min(other.start),
            end: self.end.max(other.end),
        }
    }

    pub fn slice<'a>(&self, s: &'a str) -> &'a str {
        &s[self.start..self.end]
    }
}

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum TokenKind {
    Comma,
    Tilde,
    Colon,
    Operator,
    Semicolon,
    OpenParen,
    ClosedParen,
    OpenBrace,
    ClosedBrace,
    Word,
    Number,
    EOF,
}

#[derive(Debug, Copy, Clone)]
pub struct Token {
    kind: TokenKind,
    span: Span,
}

impl Token {
    fn new(kind: TokenKind, span: Span) -> Self {
        Self { kind, span }
    }

    pub fn kind(&self) -> TokenKind {
        self.kind
    }

    pub fn span(&self) -> Span {
        self.span
    }
}

pub struct Lexer<'src> {
    src: &'src str,
    peeked_token: Option<Token>,
    chars: Peekable<CharIndices<'src>>,
}

impl<'src> Lexer<'src> {
    pub fn new(src: &'src str) -> Lexer<'src> {
        Lexer {
            src,
            peeked_token: None,
            chars: src.char_indices().peekable(),
        }
    }

    fn skip_whitespace(&mut self) {
        while self.chars.peek().is_some_and(|(_, c)| c.is_whitespace()) {
            self.chars.next();
        }
    }

    fn lex_token(&mut self) -> Token {
        self.skip_whitespace();

        let Some((start, ch)) = self.chars.next() else {
            let end = self.src.len();
            return Token::new(TokenKind::EOF, Span::new(end, end));
        };

        match ch {
            ',' => Token::new(TokenKind::Comma, Span::new(start, start + 1)),
            ':' => Token::new(TokenKind::Colon, Span::new(start, start + 1)),
            ';' => Token::new(TokenKind::Semicolon, Span::new(start, start + 1)),
            '(' => Token::new(TokenKind::OpenParen, Span::new(start, start + 1)),
            ')' => Token::new(TokenKind::ClosedParen, Span::new(start, start + 1)),
            '{' => Token::new(TokenKind::OpenBrace, Span::new(start, start + 1)),
            '}' => Token::new(TokenKind::ClosedBrace, Span::new(start, start + 1)),
            _ => {
                const SPECIAL: [char; 8] = ['(', ')', '{', '}', ',', '~', ':', ';'];
                const OPERATORS: [&str; 4] = ["+", "-", "*", "/"];
                let mut end = start + 1;
                while self
                    .chars
                    .peek()
                    .is_some_and(|&(_, c)| !c.is_whitespace() && !SPECIAL.contains(&c))
                {
                    self.chars.next();
                    end += 1;
                }

                let word = &self.src[start..end];
                Token::new(
                    if word.chars().all(|c| c.is_ascii_digit()) {
                        TokenKind::Number
                    } else if OPERATORS.contains(&word) {
                        TokenKind::Operator
                    } else if word == "~" {
                        TokenKind::Tilde
                    } else {
                        TokenKind::Word
                    },
                    Span::new(start, end),
                )
            }
        }
    }

    pub fn next_token(&mut self) -> Token {
        match self.peeked_token {
            Some(token) => {
                self.peeked_token = None;
                token
            }
            None => self.lex_token(),
        }
    }

    pub fn peek_token(&mut self) -> Token {
        match self.peeked_token {
            Some(token) => token,
            None => {
                let token = self.lex_token();
                self.peeked_token = Some(token);
                token
            }
        }
    }
}

#[derive(Debug)]
pub struct Expr {
    kind: ExprKind,
    span: Span,
}

impl Expr {
    fn new(kind: ExprKind, span: Span) -> Self {
        Self { kind, span }
    }
}

#[derive(Debug)]
enum ExprKind {
    Word,
    Number,
    OpFunc {
        op: Token,
    },
    Grouped {
        expr: Box<Expr>,
    },
    Concat {
        lhs: Box<Expr>,
        rhs: Box<Expr>,
    },
    Composed {
        lhs: Box<Expr>,
        rhs: Box<Expr>,
    },
    Binary {
        lhs: Box<Expr>,
        rhs: Box<Expr>,
        op: Token,
    },
}

#[derive(Debug)]
pub enum Type {
    Named {
        name: Span,
    },
    Var {
        name: Span,
    },
    Multivar {
        name: Span,
    },
    Quotation {
        inputs: Vec<Type>,
        outputs: Vec<Type>,
        span: Span,
    },
}

#[derive(Debug)]
pub enum Def {
    WordDef {
        word: Span,
        inputs: Vec<Type>,
        outputs: Vec<Type>,
        expr: Expr,
    },
}

#[derive(Debug)]
pub enum ParseError {
    UnclosedParen {
        open_span: Span,
        thing: &'static str,
    },
    Expected {
        expected: &'static str,
        found: Token,
    },
}

fn index_to_line_col(source: &str, index: usize) -> (usize, usize) {
    source
        .chars()
        .take(index)
        .fold((1, 1), |(line, column), ch| match ch {
            '\n' => (line + 1, 1),
            _ => (line, column + 1),
        })
}

pub fn print_parse_error(path: &std::path::Path, src: &str, err: ParseError) {
    let (reason, span) = match err {
        ParseError::Expected { expected, found } => (
            format!(
                "expected {expected} but found {}",
                if let TokenKind::EOF = found.kind {
                    "end of file".to_string()
                } else {
                    format!("`{}`", found.span.slice(src))
                }
            ),
            found.span,
        ),
        ParseError::UnclosedParen { open_span, thing } => (format!("unclosed {thing}"), open_span),
    };

    let (line, col) = index_to_line_col(src, span.start);
    let line_len = line.to_string().len();

    eprintln!("parse error: {reason}");
    eprintln!(" ---> [{}:{line}:{col}]", path.display());
    eprintln!();
    eprintln!(
        " {line} | {}",
        src.lines().nth(line - 1).unwrap_or_default()
    );
    eprintln!(
        " {}   {}",
        " ".repeat(line_len + col - 1),
        "^".repeat(1.max(span.end - span.start))
    );
}

pub struct Parser<'src> {
    lexer: Lexer<'src>,
}

impl<'src> Parser<'src> {
    pub fn new(src: &'src str) -> Parser<'src> {
        Parser {
            lexer: Lexer::new(src),
        }
    }

    fn expect_token(
        &mut self,
        expected: TokenKind,
        message: &'static str,
    ) -> Result<Token, ParseError> {
        let token = self.lexer.next_token();
        if token.kind == expected {
            Ok(token)
        } else {
            Err(ParseError::Expected {
                expected: message,
                found: token,
            })
        }
    }

    pub fn parse(&mut self) -> Result<Vec<Def>, ParseError> {
        let mut defs = Vec::new();

        while self.lexer.peek_token().kind != TokenKind::EOF {
            defs.push(self.parse_def()?);
        }

        Ok(defs)
    }

    fn parse_def(&mut self) -> Result<Def, ParseError> {
        self.parse_word_def()
    }

    fn parse_word_def(&mut self) -> Result<Def, ParseError> {
        let word = self.expect_token(TokenKind::Word, "word for start of block")?;

        let paren = self.lexer.peek_token();
        let TokenKind::OpenParen = paren.kind else {
            return Err(ParseError::Expected {
                expected: "`(` for start of signature",
                found: paren,
            });
        };

        let Type::Quotation {
            inputs, outputs, ..
        } = self.parse_type()?
        else {
            unreachable!();
        };

        let (expr, _) = self.parse_block()?;

        Ok(Def::WordDef {
            word: word.span,
            inputs,
            outputs,
            expr,
        })
    }

    fn parse_type(&mut self) -> Result<Type, ParseError> {
        let token = self.lexer.next_token();

        match token.kind {
            TokenKind::Word => {
                let c = token.span.slice(self.lexer.src).chars().next().unwrap();
                if c == '*' {
                    Ok(Type::Multivar { name: token.span })
                } else if c.is_ascii_lowercase() {
                    Ok(Type::Var { name: token.span })
                } else {
                    Ok(Type::Named { name: token.span })
                }
            }
            TokenKind::OpenParen => {
                let mut inputs = Vec::new();
                let mut peeked = self.lexer.peek_token();
                while peeked.kind != TokenKind::Tilde && peeked.kind != TokenKind::EOF {
                    inputs.push(self.parse_type()?);
                    peeked = self.lexer.peek_token();
                }

                self.expect_token(TokenKind::Tilde, "`~` for type signature")?;

                let mut outputs = Vec::new();
                let mut peeked = self.lexer.peek_token();
                while peeked.kind != TokenKind::ClosedParen && peeked.kind != TokenKind::EOF {
                    outputs.push(self.parse_type()?);
                    peeked = self.lexer.peek_token();
                }

                let rparen =
                    self.expect_token(TokenKind::ClosedParen, "`)` to finish type signature")?;

                Ok(Type::Quotation {
                    inputs,
                    outputs,
                    span: token.span.merge(rparen.span),
                })
            }
            _ => Err(ParseError::Expected {
                expected: "type",
                found: token,
            }),
        }
    }

    fn parse_block(&mut self) -> Result<(Expr, Span), ParseError> {
        let colon = self.expect_token(TokenKind::Colon, "`:` for start of block")?;
        let expr = self.parse_expr()?;

        let semicolon = self.lexer.next_token();
        let TokenKind::Semicolon = semicolon.kind else {
            return Err(ParseError::UnclosedParen {
                open_span: colon.span,
                thing: "block",
            });
        };

        Ok((expr, colon.span.merge(semicolon.span)))
    }

    pub fn parse_expr(&mut self) -> Result<Expr, ParseError> {
        self.parse_composed_expr()
    }

    fn parse_composed_expr(&mut self) -> Result<Expr, ParseError> {
        let mut lhs = self.parse_binary_expr()?;

        while let TokenKind::Number | TokenKind::Word | TokenKind::OpenParen =
            self.lexer.peek_token().kind
        {
            let rhs = self.parse_binary_expr()?;
            let span = lhs.span.merge(rhs.span);
            lhs = Expr::new(
                ExprKind::Composed {
                    lhs: Box::new(lhs),
                    rhs: Box::new(rhs),
                },
                span,
            );
        }

        Ok(lhs)
    }

    fn parse_binary_expr(&mut self) -> Result<Expr, ParseError> {
        let mut lhs = self.parse_concat_expr()?;

        while let TokenKind::Operator = self.lexer.peek_token().kind {
            let op = self.lexer.next_token();

            let rhs = self.parse_concat_expr()?;
            let span = lhs.span.merge(rhs.span);
            lhs = Expr::new(
                ExprKind::Binary {
                    lhs: Box::new(lhs),
                    rhs: Box::new(rhs),
                    op,
                },
                span,
            );
        }

        Ok(lhs)
    }

    fn parse_concat_expr(&mut self) -> Result<Expr, ParseError> {
        let mut lhs = self.parse_primary_expr()?;

        while let TokenKind::Comma = self.lexer.peek_token().kind {
            self.lexer.next_token();

            let rhs = self.parse_primary_expr()?;
            let span = lhs.span.merge(rhs.span);
            lhs = Expr::new(
                ExprKind::Concat {
                    lhs: Box::new(lhs),
                    rhs: Box::new(rhs),
                },
                span,
            );
        }

        Ok(lhs)
    }

    fn parse_primary_expr(&mut self) -> Result<Expr, ParseError> {
        let token = self.lexer.next_token();

        match token.kind {
            TokenKind::Word => Ok(Expr::new(ExprKind::Word, token.span)),
            TokenKind::Number => Ok(Expr::new(ExprKind::Number, token.span)),
            TokenKind::OpenParen => {
                if let TokenKind::Operator = self.lexer.peek_token().kind {
                    let op = self.lexer.next_token();
                    let rparen = self.lexer.next_token();
                    let Token {
                        kind: TokenKind::ClosedParen,
                        span,
                    } = rparen
                    else {
                        return Err(ParseError::Expected {
                            expected: "`)` to close binary operator function",
                            found: rparen,
                        });
                    };
                    Ok(Expr::new(ExprKind::OpFunc { op }, token.span.merge(span)))
                } else {
                    let expr = self.parse_expr()?;
                    let Token {
                        kind: TokenKind::ClosedParen,
                        span,
                    } = self.lexer.next_token()
                    else {
                        return Err(ParseError::UnclosedParen {
                            open_span: token.span,
                            thing: "parenthesized expression",
                        });
                    };
                    Ok(Expr::new(
                        ExprKind::Grouped {
                            expr: Box::new(expr),
                        },
                        token.span.merge(span),
                    ))
                }
            }
            _ => Err(ParseError::Expected {
                expected: "expression",
                found: token,
            }),
        }
    }
}
