//! Safe bounded declarative expression engine (`{{ ... }}`) — ADR-006.
//!
//! Zero `eval`, zero shell/SQL/filesystem/credential access. Enforces hard limits
//! on source length, AST nesting depth, evaluation operations, and output size.

use serde_json::{Map, Value};
use thiserror::Error;

pub const MAX_EXPRESSION_BYTES: usize = 4 * 1024;
pub const MAX_AST_DEPTH: usize = 16;
pub const MAX_EVAL_OPS: usize = 512;
pub const MAX_OUTPUT_BYTES: usize = 64 * 1024;

const ALLOWED_ROOTS: [&str; 5] = ["input", "nodes", "execution", "workflow", "variables"];

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ExpressionError {
    #[error("expression exceeds maximum length of {MAX_EXPRESSION_BYTES} bytes")]
    TooLong,
    #[error("expression exceeds maximum AST depth of {MAX_AST_DEPTH}")]
    TooDeep,
    #[error("expression exceeded maximum evaluation budget of {MAX_EVAL_OPS} operations")]
    OpBudgetExceeded,
    #[error("interpolated string exceeds maximum size of {MAX_OUTPUT_BYTES} bytes")]
    OutputTooLarge,
    #[error("unterminated template expression `{{{{ ... }}}}`")]
    UnterminatedTemplate,
    #[error(
        "disallowed root namespace `{0}` (allowed: input, nodes, execution, workflow, variables)"
    )]
    DisallowedRoot(String),
    #[error("unknown function `{0}`")]
    UnknownFunction(String),
    #[error("division by zero")]
    DivisionByZero,
    #[error("parse error: {0}")]
    Parse(String),
}

#[derive(Debug, Clone)]
pub struct EvalScope {
    pub input: Value,
    pub nodes: Map<String, Value>,
    pub execution: Value,
    pub workflow: Value,
    pub variables: Value,
}

impl EvalScope {
    pub fn empty() -> Self {
        Self {
            input: Value::Null,
            nodes: Map::new(),
            execution: Value::Null,
            workflow: Value::Null,
            variables: Value::Object(Map::new()),
        }
    }

    fn resolve_root(&self, root: &str) -> Result<&Value, ExpressionError> {
        match root {
            "input" => Ok(&self.input),
            "execution" => Ok(&self.execution),
            "workflow" => Ok(&self.workflow),
            "variables" => Ok(&self.variables),
            _ => Err(ExpressionError::DisallowedRoot(root.to_string())),
        }
    }
}

/// Statically validates every `{{ ... }}` expression inside a JSON config value.
pub fn validate_value_expressions(value: &Value) -> Result<(), ExpressionError> {
    match value {
        Value::String(text) => validate_template(text),
        Value::Array(items) => {
            for item in items {
                validate_value_expressions(item)?;
            }
            Ok(())
        }
        Value::Object(map) => {
            for val in map.values() {
                validate_value_expressions(val)?;
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

/// Resolves all `{{ ... }}` templates recursively across a JSON value.
pub fn resolve_value(value: &Value, scope: &EvalScope) -> Result<Value, ExpressionError> {
    match value {
        Value::String(text) => resolve_template(text, scope),
        Value::Array(items) => {
            let mut out = Vec::with_capacity(items.len());
            for item in items {
                out.push(resolve_value(item, scope)?);
            }
            Ok(Value::Array(out))
        }
        Value::Object(map) => {
            let mut out = Map::with_capacity(map.len());
            for (k, v) in map {
                out.insert(k.clone(), resolve_value(v, scope)?);
            }
            Ok(Value::Object(out))
        }
        other => Ok(other.clone()),
    }
}

/// Evaluates a standalone expression (without `{{ }}` delimiters) directly to a JSON `Value`.
pub fn eval_expression(source: &str, scope: &EvalScope) -> Result<Value, ExpressionError> {
    if source.len() > MAX_EXPRESSION_BYTES {
        return Err(ExpressionError::TooLong);
    }
    let expr = parse_expression(source)?;
    let mut ops = 0usize;
    eval_ast(&expr, scope, &mut ops)
}

pub fn is_truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|f| f != 0.0 && !f.is_nan()),
        Value::String(s) => !s.is_empty(),
        Value::Array(a) => !a.is_empty(),
        Value::Object(o) => !o.is_empty(),
    }
}

fn validate_template(text: &str) -> Result<(), ExpressionError> {
    if !text.contains("{{") {
        return Ok(());
    }
    for segment in split_template(text)? {
        if let TemplatePart::Expr(expr_src) = segment {
            if expr_src.len() > MAX_EXPRESSION_BYTES {
                return Err(ExpressionError::TooLong);
            }
            let _ = parse_expression(expr_src)?;
        }
    }
    Ok(())
}

fn resolve_template(text: &str, scope: &EvalScope) -> Result<Value, ExpressionError> {
    if !text.contains("{{") {
        return Ok(Value::String(text.to_string()));
    }

    let parts = split_template(text)?;
    if parts.len() == 1
        && let TemplatePart::Expr(expr_src) = parts[0]
    {
        return eval_expression(expr_src, scope);
    }

    let mut out = String::new();
    for part in parts {
        match part {
            TemplatePart::Literal(lit) => out.push_str(lit),
            TemplatePart::Expr(expr_src) => {
                let value = eval_expression(expr_src, scope)?;
                match value {
                    Value::Null => {}
                    Value::String(s) => out.push_str(&s),
                    Value::Bool(b) => out.push_str(if b { "true" } else { "false" }),
                    Value::Number(n) => out.push_str(&n.to_string()),
                    other => out.push_str(&other.to_string()),
                }
            }
        }
        if out.len() > MAX_OUTPUT_BYTES {
            return Err(ExpressionError::OutputTooLarge);
        }
    }

    Ok(Value::String(out))
}

#[derive(Debug, Clone, Copy)]
enum TemplatePart<'a> {
    Literal(&'a str),
    Expr(&'a str),
}

fn split_template(input: &str) -> Result<Vec<TemplatePart<'_>>, ExpressionError> {
    let mut parts = Vec::new();
    let mut rest = input;

    while let Some(start) = rest.find("{{") {
        if start > 0 {
            parts.push(TemplatePart::Literal(&rest[..start]));
        }
        let after_open = &rest[start + 2..];
        let Some(end) = after_open.find("}}") else {
            return Err(ExpressionError::UnterminatedTemplate);
        };
        parts.push(TemplatePart::Expr(after_open[..end].trim()));
        rest = &after_open[end + 2..];
    }

    if !rest.is_empty() {
        parts.push(TemplatePart::Literal(rest));
    }

    Ok(parts)
}

#[derive(Debug, Clone, PartialEq)]
enum Token {
    Ident(String),
    Number(f64),
    Str(String),
    True,
    False,
    Null,
    Dot,
    Comma,
    LParen,
    RParen,
    LBracket,
    RBracket,
    Plus,
    Minus,
    Star,
    Slash,
    Bang,
    EqEq,
    BangEq,
    Lt,
    LtEq,
    Gt,
    GtEq,
    AndAnd,
    OrOr,
    NullCoalesce,
}

fn tokenize(source: &str) -> Result<Vec<Token>, ExpressionError> {
    let mut tokens = Vec::new();
    let chars: Vec<char> = source.chars().collect();
    let mut i = 0;

    while i < chars.len() {
        let ch = chars[i];
        if ch.is_whitespace() {
            i += 1;
            continue;
        }

        match ch {
            '.' => {
                tokens.push(Token::Dot);
                i += 1;
            }
            ',' => {
                tokens.push(Token::Comma);
                i += 1;
            }
            '(' => {
                tokens.push(Token::LParen);
                i += 1;
            }
            ')' => {
                tokens.push(Token::RParen);
                i += 1;
            }
            '[' => {
                tokens.push(Token::LBracket);
                i += 1;
            }
            ']' => {
                tokens.push(Token::RBracket);
                i += 1;
            }
            '+' => {
                tokens.push(Token::Plus);
                i += 1;
            }
            '-' => {
                tokens.push(Token::Minus);
                i += 1;
            }
            '*' => {
                tokens.push(Token::Star);
                i += 1;
            }
            '/' => {
                tokens.push(Token::Slash);
                i += 1;
            }
            '!' => {
                if chars.get(i + 1) == Some(&'=') {
                    tokens.push(Token::BangEq);
                    i += 2;
                } else {
                    tokens.push(Token::Bang);
                    i += 1;
                }
            }
            '=' => {
                if chars.get(i + 1) == Some(&'=') {
                    tokens.push(Token::EqEq);
                    i += 2;
                } else {
                    return Err(ExpressionError::Parse("unexpected `=` (use `==`)".into()));
                }
            }
            '<' => {
                if chars.get(i + 1) == Some(&'=') {
                    tokens.push(Token::LtEq);
                    i += 2;
                } else {
                    tokens.push(Token::Lt);
                    i += 1;
                }
            }
            '>' => {
                if chars.get(i + 1) == Some(&'=') {
                    tokens.push(Token::GtEq);
                    i += 2;
                } else {
                    tokens.push(Token::Gt);
                    i += 1;
                }
            }
            '&' if chars.get(i + 1) == Some(&'&') => {
                tokens.push(Token::AndAnd);
                i += 2;
            }
            '|' if chars.get(i + 1) == Some(&'|') => {
                tokens.push(Token::OrOr);
                i += 2;
            }
            '?' if chars.get(i + 1) == Some(&'?') => {
                tokens.push(Token::NullCoalesce);
                i += 2;
            }
            '"' | '\'' => {
                let quote = ch;
                i += 1;
                let mut buf = String::new();
                let mut closed = false;
                while i < chars.len() {
                    if chars[i] == '\\' && i + 1 < chars.len() {
                        i += 1;
                        buf.push(match chars[i] {
                            'n' => '\n',
                            't' => '\t',
                            'r' => '\r',
                            other => other,
                        });
                        i += 1;
                    } else if chars[i] == quote {
                        closed = true;
                        i += 1;
                        break;
                    } else {
                        buf.push(chars[i]);
                        i += 1;
                    }
                }
                if !closed {
                    return Err(ExpressionError::Parse("unterminated string literal".into()));
                }
                tokens.push(Token::Str(buf));
            }
            c if c.is_ascii_digit() => {
                let start = i;
                while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.') {
                    i += 1;
                }
                let raw: String = chars[start..i].iter().collect();
                let num: f64 = raw
                    .parse()
                    .map_err(|_| ExpressionError::Parse(format!("invalid number `{raw}`")))?;
                tokens.push(Token::Number(num));
            }
            c if c.is_ascii_alphabetic() || c == '_' => {
                let start = i;
                while i < chars.len()
                    && (chars[i].is_ascii_alphanumeric() || chars[i] == '_' || chars[i] == '-')
                {
                    i += 1;
                }
                let word: String = chars[start..i].iter().collect();
                match word.as_str() {
                    "true" => tokens.push(Token::True),
                    "false" => tokens.push(Token::False),
                    "null" => tokens.push(Token::Null),
                    _ => tokens.push(Token::Ident(word)),
                }
            }
            other => {
                return Err(ExpressionError::Parse(format!(
                    "unexpected character `{other}`"
                )));
            }
        }
    }

    Ok(tokens)
}

#[derive(Debug, Clone)]
enum Expr {
    Literal(Value),
    Path(String, Vec<PathSegment>),
    UnaryNot(Box<Expr>),
    UnaryNeg(Box<Expr>),
    Binary(BinOp, Box<Expr>, Box<Expr>),
    Call(String, Vec<Expr>),
}

#[derive(Debug, Clone)]
enum PathSegment {
    Key(String),
    Index(usize),
}

#[derive(Debug, Clone, Copy)]
enum BinOp {
    NullCoalesce,
    Or,
    And,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    Add,
    Sub,
    Mul,
    Div,
}

struct Parser {
    tokens: Vec<Token>,
    pos: usize,
}

fn parse_expression(source: &str) -> Result<Expr, ExpressionError> {
    let tokens = tokenize(source)?;
    if tokens.is_empty() {
        return Err(ExpressionError::Parse("empty expression".into()));
    }
    let mut parser = Parser { tokens, pos: 0 };
    let expr = parser.parse_coalesce(0)?;
    if parser.pos < parser.tokens.len() {
        return Err(ExpressionError::Parse("unexpected trailing tokens".into()));
    }
    Ok(expr)
}

impl Parser {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.pos)
    }

    fn next(&mut self) -> Option<Token> {
        if self.pos < self.tokens.len() {
            let tok = self.tokens[self.pos].clone();
            self.pos += 1;
            Some(tok)
        } else {
            None
        }
    }

    fn check_depth(depth: usize) -> Result<(), ExpressionError> {
        if depth > MAX_AST_DEPTH {
            Err(ExpressionError::TooDeep)
        } else {
            Ok(())
        }
    }

    fn parse_coalesce(&mut self, depth: usize) -> Result<Expr, ExpressionError> {
        Self::check_depth(depth)?;
        let mut left = self.parse_or(depth + 1)?;
        while matches!(self.peek(), Some(Token::NullCoalesce)) {
            self.next();
            let right = self.parse_or(depth + 1)?;
            left = Expr::Binary(BinOp::NullCoalesce, Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    fn parse_or(&mut self, depth: usize) -> Result<Expr, ExpressionError> {
        Self::check_depth(depth)?;
        let mut left = self.parse_and(depth + 1)?;
        while matches!(self.peek(), Some(Token::OrOr)) {
            self.next();
            let right = self.parse_and(depth + 1)?;
            left = Expr::Binary(BinOp::Or, Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    fn parse_and(&mut self, depth: usize) -> Result<Expr, ExpressionError> {
        Self::check_depth(depth)?;
        let mut left = self.parse_equality(depth + 1)?;
        while matches!(self.peek(), Some(Token::AndAnd)) {
            self.next();
            let right = self.parse_equality(depth + 1)?;
            left = Expr::Binary(BinOp::And, Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    fn parse_equality(&mut self, depth: usize) -> Result<Expr, ExpressionError> {
        Self::check_depth(depth)?;
        let mut left = self.parse_comparison(depth + 1)?;
        loop {
            let op = match self.peek() {
                Some(Token::EqEq) => BinOp::Eq,
                Some(Token::BangEq) => BinOp::Ne,
                _ => break,
            };
            self.next();
            let right = self.parse_comparison(depth + 1)?;
            left = Expr::Binary(op, Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    fn parse_comparison(&mut self, depth: usize) -> Result<Expr, ExpressionError> {
        Self::check_depth(depth)?;
        let mut left = self.parse_term(depth + 1)?;
        loop {
            let op = match self.peek() {
                Some(Token::Lt) => BinOp::Lt,
                Some(Token::LtEq) => BinOp::Le,
                Some(Token::Gt) => BinOp::Gt,
                Some(Token::GtEq) => BinOp::Ge,
                _ => break,
            };
            self.next();
            let right = self.parse_term(depth + 1)?;
            left = Expr::Binary(op, Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    fn parse_term(&mut self, depth: usize) -> Result<Expr, ExpressionError> {
        Self::check_depth(depth)?;
        let mut left = self.parse_factor(depth + 1)?;
        loop {
            let op = match self.peek() {
                Some(Token::Plus) => BinOp::Add,
                Some(Token::Minus) => BinOp::Sub,
                _ => break,
            };
            self.next();
            let right = self.parse_factor(depth + 1)?;
            left = Expr::Binary(op, Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    fn parse_factor(&mut self, depth: usize) -> Result<Expr, ExpressionError> {
        Self::check_depth(depth)?;
        let mut left = self.parse_unary(depth + 1)?;
        loop {
            let op = match self.peek() {
                Some(Token::Star) => BinOp::Mul,
                Some(Token::Slash) => BinOp::Div,
                _ => break,
            };
            self.next();
            let right = self.parse_unary(depth + 1)?;
            left = Expr::Binary(op, Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    fn parse_unary(&mut self, depth: usize) -> Result<Expr, ExpressionError> {
        Self::check_depth(depth)?;
        match self.peek() {
            Some(Token::Bang) => {
                self.next();
                Ok(Expr::UnaryNot(Box::new(self.parse_unary(depth + 1)?)))
            }
            Some(Token::Minus) => {
                self.next();
                Ok(Expr::UnaryNeg(Box::new(self.parse_unary(depth + 1)?)))
            }
            _ => self.parse_primary(depth + 1),
        }
    }

    fn parse_primary(&mut self, depth: usize) -> Result<Expr, ExpressionError> {
        Self::check_depth(depth)?;
        match self.next() {
            Some(Token::Null) => Ok(Expr::Literal(Value::Null)),
            Some(Token::True) => Ok(Expr::Literal(Value::Bool(true))),
            Some(Token::False) => Ok(Expr::Literal(Value::Bool(false))),
            Some(Token::Str(s)) => Ok(Expr::Literal(Value::String(s))),
            Some(Token::Number(n)) => {
                let value = if n.fract() == 0.0 && n >= i64::MIN as f64 && n <= i64::MAX as f64 {
                    Value::from(n as i64)
                } else {
                    serde_json::Number::from_f64(n)
                        .map(Value::Number)
                        .ok_or_else(|| ExpressionError::Parse("non-finite number".into()))?
                };
                Ok(Expr::Literal(value))
            }
            Some(Token::LParen) => {
                let inner = self.parse_coalesce(depth + 1)?;
                if !matches!(self.next(), Some(Token::RParen)) {
                    return Err(ExpressionError::Parse("expected closing `)`".into()));
                }
                Ok(inner)
            }
            Some(Token::Ident(name)) => {
                if matches!(self.peek(), Some(Token::LParen)) {
                    self.next();
                    let mut args = Vec::new();
                    if !matches!(self.peek(), Some(Token::RParen)) {
                        loop {
                            args.push(self.parse_coalesce(depth + 1)?);
                            if matches!(self.peek(), Some(Token::Comma)) {
                                self.next();
                            } else {
                                break;
                            }
                        }
                    }
                    if !matches!(self.next(), Some(Token::RParen)) {
                        return Err(ExpressionError::Parse(
                            "expected `)` after arguments".into(),
                        ));
                    }
                    if !matches!(
                        name.as_str(),
                        "len" | "lower" | "upper" | "trim" | "contains"
                    ) {
                        return Err(ExpressionError::UnknownFunction(name));
                    }
                    Ok(Expr::Call(name, args))
                } else {
                    if !ALLOWED_ROOTS.contains(&name.as_str()) {
                        return Err(ExpressionError::DisallowedRoot(name));
                    }
                    let mut segments = Vec::new();
                    loop {
                        match self.peek() {
                            Some(Token::Dot) => {
                                self.next();
                                match self.next() {
                                    Some(Token::Ident(key)) => segments.push(PathSegment::Key(key)),
                                    _ => {
                                        return Err(ExpressionError::Parse(
                                            "expected field identifier after `.`".into(),
                                        ));
                                    }
                                }
                            }
                            Some(Token::LBracket) => {
                                self.next();
                                match self.next() {
                                    Some(Token::Number(idx))
                                        if idx >= 0.0 && idx.fract() == 0.0 =>
                                    {
                                        segments.push(PathSegment::Index(idx as usize));
                                    }
                                    Some(Token::Str(key)) => segments.push(PathSegment::Key(key)),
                                    _ => {
                                        return Err(ExpressionError::Parse(
                                            "invalid index in `[...]`".into(),
                                        ));
                                    }
                                }
                                if !matches!(self.next(), Some(Token::RBracket)) {
                                    return Err(ExpressionError::Parse(
                                        "expected closing `]`".into(),
                                    ));
                                }
                            }
                            _ => break,
                        }
                    }
                    Ok(Expr::Path(name, segments))
                }
            }
            _ => Err(ExpressionError::Parse(
                "unexpected token in expression".into(),
            )),
        }
    }
}

fn tick(ops: &mut usize) -> Result<(), ExpressionError> {
    *ops += 1;
    if *ops > MAX_EVAL_OPS {
        Err(ExpressionError::OpBudgetExceeded)
    } else {
        Ok(())
    }
}

fn eval_ast(expr: &Expr, scope: &EvalScope, ops: &mut usize) -> Result<Value, ExpressionError> {
    tick(ops)?;

    match expr {
        Expr::Literal(v) => Ok(v.clone()),
        Expr::Path(root, segments) => {
            let mut current: Option<&Value> = if root == "nodes" {
                let Some(PathSegment::Key(node_id)) = segments.first() else {
                    return Ok(Value::Null);
                };
                let mut cur = scope.nodes.get(node_id);
                for seg in &segments[1..] {
                    cur = step_path(cur, seg);
                }
                return Ok(cur.cloned().unwrap_or(Value::Null));
            } else {
                Some(scope.resolve_root(root)?)
            };

            for seg in segments {
                current = step_path(current, seg);
            }
            Ok(current.cloned().unwrap_or(Value::Null))
        }
        Expr::UnaryNot(inner) => Ok(Value::Bool(!is_truthy(&eval_ast(inner, scope, ops)?))),
        Expr::UnaryNeg(inner) => {
            let v = eval_ast(inner, scope, ops)?;
            let n = v.as_f64().unwrap_or(0.0);
            Ok(number_value(-n))
        }
        Expr::Binary(op, left, right) => match op {
            BinOp::NullCoalesce => {
                let lv = eval_ast(left, scope, ops)?;
                if !lv.is_null() {
                    Ok(lv)
                } else {
                    eval_ast(right, scope, ops)
                }
            }
            BinOp::Or => {
                let lv = eval_ast(left, scope, ops)?;
                if is_truthy(&lv) {
                    Ok(Value::Bool(true))
                } else {
                    Ok(Value::Bool(is_truthy(&eval_ast(right, scope, ops)?)))
                }
            }
            BinOp::And => {
                let lv = eval_ast(left, scope, ops)?;
                if !is_truthy(&lv) {
                    Ok(Value::Bool(false))
                } else {
                    Ok(Value::Bool(is_truthy(&eval_ast(right, scope, ops)?)))
                }
            }
            _ => {
                let lv = eval_ast(left, scope, ops)?;
                let rv = eval_ast(right, scope, ops)?;
                eval_binary(*op, lv, rv)
            }
        },
        Expr::Call(name, args) => {
            let mut values = Vec::with_capacity(args.len());
            for arg in args {
                values.push(eval_ast(arg, scope, ops)?);
            }
            eval_fn(name, &values)
        }
    }
}

fn step_path<'a>(current: Option<&'a Value>, seg: &PathSegment) -> Option<&'a Value> {
    let val = current?;
    match seg {
        PathSegment::Key(key) => val.as_object()?.get(key),
        PathSegment::Index(idx) => val.as_array()?.get(*idx),
    }
}

fn eval_binary(op: BinOp, lv: Value, rv: Value) -> Result<Value, ExpressionError> {
    match op {
        BinOp::Eq => Ok(Value::Bool(lv == rv)),
        BinOp::Ne => Ok(Value::Bool(lv != rv)),
        BinOp::Lt => Ok(Value::Bool(
            compare_values(&lv, &rv).is_some_and(|o| o.is_lt()),
        )),
        BinOp::Le => Ok(Value::Bool(
            compare_values(&lv, &rv).is_some_and(|o| o.is_le()),
        )),
        BinOp::Gt => Ok(Value::Bool(
            compare_values(&lv, &rv).is_some_and(|o| o.is_gt()),
        )),
        BinOp::Ge => Ok(Value::Bool(
            compare_values(&lv, &rv).is_some_and(|o| o.is_ge()),
        )),
        BinOp::Add => match (lv, rv) {
            (Value::String(a), Value::String(b)) => Ok(Value::String(format!("{a}{b}"))),
            (a, b) => Ok(number_value(
                a.as_f64().unwrap_or(0.0) + b.as_f64().unwrap_or(0.0),
            )),
        },
        BinOp::Sub => Ok(number_value(
            lv.as_f64().unwrap_or(0.0) - rv.as_f64().unwrap_or(0.0),
        )),
        BinOp::Mul => Ok(number_value(
            lv.as_f64().unwrap_or(0.0) * rv.as_f64().unwrap_or(0.0),
        )),
        BinOp::Div => {
            let denom = rv.as_f64().unwrap_or(0.0);
            if denom == 0.0 {
                return Err(ExpressionError::DivisionByZero);
            }
            Ok(number_value(lv.as_f64().unwrap_or(0.0) / denom))
        }
        BinOp::NullCoalesce | BinOp::Or | BinOp::And => unreachable!(),
    }
}

fn compare_values(a: &Value, b: &Value) -> Option<std::cmp::Ordering> {
    if let (Some(fa), Some(fb)) = (a.as_f64(), b.as_f64()) {
        fa.partial_cmp(&fb)
    } else if let (Some(sa), Some(sb)) = (a.as_str(), b.as_str()) {
        Some(sa.cmp(sb))
    } else {
        None
    }
}

fn number_value(n: f64) -> Value {
    if n.fract() == 0.0 && n >= i64::MIN as f64 && n <= i64::MAX as f64 {
        Value::from(n as i64)
    } else {
        serde_json::Number::from_f64(n)
            .map(Value::Number)
            .unwrap_or(Value::Null)
    }
}

fn eval_fn(name: &str, args: &[Value]) -> Result<Value, ExpressionError> {
    match name {
        "len" => {
            let count = match args.first() {
                Some(Value::String(s)) => s.chars().count(),
                Some(Value::Array(a)) => a.len(),
                Some(Value::Object(o)) => o.len(),
                _ => 0,
            };
            Ok(Value::from(count as u64))
        }
        "lower" => Ok(Value::String(
            args.first()
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_lowercase(),
        )),
        "upper" => Ok(Value::String(
            args.first()
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_uppercase(),
        )),
        "trim" => Ok(Value::String(
            args.first()
                .and_then(Value::as_str)
                .unwrap_or_default()
                .trim()
                .to_string(),
        )),
        "contains" => {
            let haystack = args.first().and_then(Value::as_str).unwrap_or_default();
            let needle = args.get(1).and_then(Value::as_str).unwrap_or_default();
            Ok(Value::Bool(haystack.contains(needle)))
        }
        other => Err(ExpressionError::UnknownFunction(other.to_string())),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn resolves_paths_comparisons_coalescing_and_templates() {
        let mut scope = EvalScope::empty();
        scope.input = json!({ "customer": { "name": "Alice", "total": 150 } });
        scope
            .nodes
            .insert("http_1".into(), json!({ "output": { "status": 200 } }));

        assert_eq!(
            resolve_value(&json!("Hello {{ input.customer.name }}"), &scope).unwrap(),
            json!("Hello Alice")
        );
        assert_eq!(
            resolve_value(
                &json!("{{ input.customer.total >= 100 && nodes.http_1.output.status == 200 }}"),
                &scope
            )
            .unwrap(),
            json!(true)
        );
        assert_eq!(
            resolve_value(&json!("{{ input.missing ?? 'fallback' }}"), &scope).unwrap(),
            json!("fallback")
        );
    }

    #[test]
    fn blocks_credentials_root_and_excessive_nesting() {
        let scope = EvalScope::empty();
        assert!(matches!(
            eval_expression("credentials.stripe.secret", &scope),
            Err(ExpressionError::DisallowedRoot(_))
        ));

        let deep = format!("{}1{}", "(".repeat(25), ")".repeat(25));
        assert!(matches!(
            eval_expression(&deep, &scope),
            Err(ExpressionError::TooDeep)
        ));
    }
}
