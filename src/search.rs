/// A parsed search query AST.
#[derive(Debug, Clone, PartialEq)]
pub enum QueryNode {
    Term(String),
    Phrase(String),
    Regex(String, String),
    File(String),
    Title(String),
    Path(String),
    Tag(String),
    Content(String),
    Property(String, String),
    Task(Option<String>),
    TaskTodo(Option<String>),
    TaskDone(Option<String>),
    Line(Vec<QueryNode>),
    Section(Vec<QueryNode>),
    Not(Box<QueryNode>),
    And(Box<QueryNode>, Box<QueryNode>),
    Or(Box<QueryNode>, Box<QueryNode>),
}

#[derive(Debug, Clone, PartialEq)]
enum Token {
    Word(String),
    Phrase(String),
    Regex(String, String),
    LParen,
    RParen,
    Neg,
    Or,
    Scope(String, String), // e.g. line: (a b)
    Field(String, String), // e.g. tag:work
}

fn tokenize(input: &str) -> Result<Vec<Token>, String> {
    let mut tokens = Vec::new();
    let mut chars = input.chars().peekable();

    while let Some(&c) = chars.peek() {
        if c.is_whitespace() {
            chars.next();
        } else if c == '(' {
            tokens.push(Token::LParen);
            chars.next();
        } else if c == ')' {
            tokens.push(Token::RParen);
            chars.next();
        } else if c == '-' && tokens.is_empty() || c == '-' && matches!(chars.peek(), Some(_)) {
            // Negation is tricky; we'll treat '-' followed by non-whitespace as neg.
            chars.next();
            tokens.push(Token::Neg);
        } else if c == '"' {
            chars.next();
            let mut s = String::new();
            while let Some(ch) = chars.next() {
                if ch == '"' {
                    break;
                }
                s.push(ch);
            }
            tokens.push(Token::Phrase(s));
        } else if c == '/' {
            chars.next();
            let mut pat = String::new();
            while let Some(ch) = chars.next() {
                if ch == '/' {
                    break;
                }
                pat.push(ch);
            }
            let mut flags = String::new();
            while let Some(&f) = chars.peek() {
                if f.is_alphabetic() {
                    flags.push(f);
                    chars.next();
                } else {
                    break;
                }
            }
            tokens.push(Token::Regex(pat, flags));
        } else if c.is_alphanumeric() || c == '_' || c == '.' || c == '/' {
            let mut word = String::new();
            while let Some(&ch) = chars.peek() {
                if ch.is_whitespace() || ch == '(' || ch == ')' || ch == '"' {
                    break;
                }
                word.push(ch);
                chars.next();
            }

            // Check for field:value syntax
            if let Some((field, value)) = word.split_once(':') {
                if !value.is_empty() {
                    let field_lower = field.to_lowercase();
                    if field_lower == "or" && word == "OR" {
                        tokens.push(Token::Or);
                    } else if field_lower == "line" || field_lower == "section" {
                        tokens.push(Token::Scope(field_lower, value.to_string()));
                    } else {
                        tokens.push(Token::Field(field_lower, value.to_string()));
                    }
                    continue;
                }
            }

            if word == "OR" {
                tokens.push(Token::Or);
            } else {
                tokens.push(Token::Word(word));
            }
        } else if c == '[' {
            // Property syntax [key:value]
            chars.next();
            let mut inner = String::new();
            while let Some(&ch) = chars.peek() {
                if ch == ']' {
                    chars.next();
                    break;
                }
                inner.push(ch);
                chars.next();
            }
            if let Some((k, v)) = inner.split_once(':') {
                tokens.push(Token::Field(format!("prop:{}", k.trim()), v.trim().to_string()));
            }
        } else {
            chars.next();
        }
    }

    Ok(tokens)
}

pub fn parse_query(input: &str) -> QueryNode {
    let tokens = tokenize(input).unwrap_or_default();
    let mut pos = 0;
    parse_or(&tokens, &mut pos)
}

fn parse_or(tokens: &[Token], pos: &mut usize) -> QueryNode {
    let mut left = parse_and(tokens, pos);
    while *pos < tokens.len() && tokens[*pos] == Token::Or {
        *pos += 1;
        let right = parse_and(tokens, pos);
        left = QueryNode::Or(Box::new(left), Box::new(right));
    }
    left
}

fn parse_and(tokens: &[Token], pos: &mut usize) -> QueryNode {
    let mut left = parse_unary(tokens, pos);
    while *pos < tokens.len() {
        match &tokens[*pos] {
            Token::Or | Token::RParen => break,
            _ => {
                let right = parse_unary(tokens, pos);
                left = QueryNode::And(Box::new(left), Box::new(right));
            }
        }
    }
    left
}

fn parse_unary(tokens: &[Token], pos: &mut usize) -> QueryNode {
    if *pos >= tokens.len() {
        return QueryNode::Term(String::new());
    }

    if tokens[*pos] == Token::Neg {
        *pos += 1;
        let inner = parse_unary(tokens, pos);
        return QueryNode::Not(Box::new(inner));
    }

    match &tokens[*pos] {
        Token::LParen => {
            *pos += 1;
            let inner = parse_or(tokens, pos);
            if *pos < tokens.len() && tokens[*pos] == Token::RParen {
                *pos += 1;
            }
            inner
        }
        Token::Word(w) => {
            let w = w.clone();
            *pos += 1;
            QueryNode::Term(w)
        }
        Token::Phrase(p) => {
            let p = p.clone();
            *pos += 1;
            QueryNode::Phrase(p)
        }
        Token::Regex(p, f) => {
            let p = p.clone();
            let f = f.clone();
            *pos += 1;
            QueryNode::Regex(p, f)
        }
        Token::Field(k, v) => {
            let k = k.clone();
            let v = v.clone();
            *pos += 1;
            match k.as_str() {
                "file" => QueryNode::File(v),
                "title" => QueryNode::Title(v),
                "path" => QueryNode::Path(v),
                "tag" => QueryNode::Tag(v),
                "content" => QueryNode::Content(v),
                "task" => QueryNode::Task(Some(v)),
                "task-todo" => QueryNode::TaskTodo(Some(v)),
                "task-done" => QueryNode::TaskDone(Some(v)),
                k if k.starts_with("prop:") => {
                    let key = k.trim_start_matches("prop:").to_string();
                    QueryNode::Property(key, v)
                }
                _ => QueryNode::Term(v),
            }
        }
        Token::Scope(scope, inner) => {
            let scope = scope.clone();
            let inner = inner.clone();
            *pos += 1;
            // Parse the inner expression recursively
            let inner_ast = parse_query(&inner);
            if scope == "line" {
                QueryNode::Line(vec![inner_ast])
            } else {
                QueryNode::Section(vec![inner_ast])
            }
        }
        _ => {
            *pos += 1;
            QueryNode::Term(String::new())
        }
    }
}
