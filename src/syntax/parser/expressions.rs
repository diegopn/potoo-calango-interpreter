use super::*;

fn expression_depth_exceeds(root: &Expression, limit: usize) -> bool {
    let mut pending = vec![(root, 1)];
    while let Some((expression, depth)) = pending.pop() {
        if depth > limit {
            return true;
        }
        match &expression.kind {
            ExpressionKind::Index(base, index) => {
                pending.push((base, depth + 1));
                pending.push((index, depth + 1));
            }
            ExpressionKind::Call { arguments, .. } => {
                pending.extend(arguments.iter().map(|argument| (argument, depth + 1)))
            }
            ExpressionKind::Unary { operand, .. } => pending.push((operand, depth + 1)),
            ExpressionKind::Binary { left, right, .. } => {
                pending.push((left, depth + 1));
                pending.push((right, depth + 1));
            }
            ExpressionKind::Formatted { value, .. } => pending.push((value, depth + 1)),
            _ => {}
        }
    }
    false
}

impl Parser {
    pub(super) fn checked_expression(
        &self,
        expression: Expression,
    ) -> Result<Expression, Vec<Diagnostic>> {
        if expression_depth_exceeds(&expression, self.max_depth) {
            Err(vec![Diagnostic::new(
                DiagnosticKind::Syntax,
                "expressão excede o limite de profundidade",
                expression.line,
                expression.column,
            )])
        } else {
            Ok(expression)
        }
    }

    pub(super) fn condition(&mut self) -> Result<Expression, Vec<Diagnostic>> {
        if self.match_symbol("(") {
            let expression = self.expression()?;
            self.expect_symbol(")")?;
            Ok(expression)
        } else {
            self.expression()
        }
    }

    pub(super) fn expression_arguments(&mut self) -> Result<Vec<Expression>, Vec<Diagnostic>> {
        self.expect_symbol("(")?;
        let mut arguments = Vec::new();
        if self.match_symbol(")") {
            self.expect_symbol(";")?;
            return Ok(arguments);
        }
        loop {
            arguments.push(self.expression()?);
            if self.match_symbol(")") {
                break;
            }
            self.expect_symbol(",")?;
        }
        self.expect_symbol(";")?;
        Ok(arguments)
    }

    pub(super) fn empty_call_arguments(&mut self) -> Result<(), Vec<Diagnostic>> {
        self.expect_symbol("(")?;
        self.expect_symbol(")")
    }

    pub(super) fn expression(&mut self) -> Result<Expression, Vec<Diagnostic>> {
        let start = self.current().range.start;
        let expression = self.expression_with_precedence(1)?;
        let end = self.previous().range.end;
        if let Some(ranges) = &mut self.expression_ranges {
            ranges.insert((expression.line, expression.column), start..end);
        }
        Ok(expression)
    }

    pub(super) fn expression_with_precedence(
        &mut self,
        minimum: u8,
    ) -> Result<Expression, Vec<Diagnostic>> {
        self.depth += 1;
        if self.depth > self.max_depth {
            self.depth -= 1;
            return Err(vec![
                self.error("expressão excede o limite de profundidade"),
            ]);
        }
        let mut left = self.prefix()?;
        loop {
            if self.check_symbol(":") && minimum <= 7 {
                self.advance();
                let width = self.dimension_size()?;
                let decimals = if self.match_symbol(":") {
                    Some(self.dimension_size()?)
                } else {
                    None
                };
                left = self.checked_expression(Expression {
                    line: left.line,
                    column: left.column,
                    kind: ExpressionKind::Formatted {
                        value: Box::new(left),
                        width,
                        decimals,
                    },
                })?;
                continue;
            }
            let Some((operator, precedence)) = self.binary_operator() else {
                break;
            };
            if precedence < minimum {
                break;
            }
            self.advance();
            if self.check_symbol("+") || self.check_symbol("-") {
                return Err(vec![self.error("use parênteses ao aplicar sinal após um operador binário, por exemplo 3 + (-2)")]);
            }
            let right = self.expression_with_precedence(precedence + 1)?;
            left = self.checked_expression(Expression {
                line: left.line,
                column: left.column,
                kind: ExpressionKind::Binary {
                    left: Box::new(left),
                    operator,
                    right: Box::new(right),
                },
            })?;
        }
        self.depth -= 1;
        Ok(left)
    }

    pub(super) fn prefix(&mut self) -> Result<Expression, Vec<Diagnostic>> {
        let token = self.advance().clone();
        let mut expression = match token.kind {
            TokenKind::Integer(value) => Expression {
                kind: ExpressionKind::Integer(value.parse().map_err(|_| {
                    vec![Diagnostic::new(
                        DiagnosticKind::Syntax,
                        "literal inteiro fora do limite",
                        token.line,
                        token.column,
                    )]
                })?),
                line: token.line,
                column: token.column,
            },
            TokenKind::Real(value) => {
                let value = value.parse::<f64>().map_err(|_| {
                    vec![Diagnostic::new(
                        DiagnosticKind::Syntax,
                        "literal real inválido",
                        token.line,
                        token.column,
                    )]
                })?;
                if !value.is_finite() {
                    return Err(vec![Diagnostic::new(
                        DiagnosticKind::Syntax,
                        "literal real fora do intervalo",
                        token.line,
                        token.column,
                    )]);
                }
                Expression {
                    kind: ExpressionKind::Real(value),
                    line: token.line,
                    column: token.column,
                }
            }
            TokenKind::Text(value) => Expression {
                kind: ExpressionKind::Text(value),
                line: token.line,
                column: token.column,
            },
            TokenKind::Character(value) => Expression {
                kind: ExpressionKind::Character(value),
                line: token.line,
                column: token.column,
            },
            TokenKind::Word(word) if word == "verdadeiro" => Expression {
                kind: ExpressionKind::Logical(true),
                line: token.line,
                column: token.column,
            },
            TokenKind::Word(word) if word == "falso" => Expression {
                kind: ExpressionKind::Logical(false),
                line: token.line,
                column: token.column,
            },
            TokenKind::Word(operator) if matches!(operator.as_str(), "nao") => {
                let operand = self.expression_with_precedence(7)?;
                Expression {
                    kind: ExpressionKind::Unary {
                        operator,
                        operand: Box::new(operand),
                    },
                    line: token.line,
                    column: token.column,
                }
            }
            TokenKind::Symbol(operator) if operator == "-" => {
                let operand = self.expression_with_precedence(7)?;
                Expression {
                    kind: ExpressionKind::Unary {
                        operator,
                        operand: Box::new(operand),
                    },
                    line: token.line,
                    column: token.column,
                }
            }
            TokenKind::Symbol(symbol) if symbol == "(" => {
                let expression = self.expression()?;
                self.expect_symbol(")")?;
                expression
            }
            TokenKind::Word(name) => {
                if self.check_symbol("(") {
                    self.advance();
                    let arguments = self.call_arguments()?;
                    Expression {
                        kind: ExpressionKind::Call { name, arguments },
                        line: token.line,
                        column: token.column,
                    }
                } else {
                    Expression {
                        kind: ExpressionKind::Variable(name),
                        line: token.line,
                        column: token.column,
                    }
                }
            }
            _ => {
                return Err(vec![Diagnostic::new(
                    DiagnosticKind::Syntax,
                    "esperada uma expressão",
                    token.line,
                    token.column,
                )]);
            }
        };
        while self.match_symbol("[") {
            let index = self.expression()?;
            self.expect_symbol("]")?;
            let (line, column) = (expression.line, expression.column);
            expression = self.checked_expression(Expression {
                kind: ExpressionKind::Index(Box::new(expression), Box::new(index)),
                line,
                column,
            })?;
        }
        self.checked_expression(expression)
    }

    pub(super) fn call_arguments(&mut self) -> Result<Vec<Expression>, Vec<Diagnostic>> {
        let mut arguments = Vec::new();
        if self.match_symbol(")") {
            return Ok(arguments);
        }
        loop {
            arguments.push(self.expression()?);
            if self.match_symbol(")") {
                break;
            }
            self.expect_symbol(",")?;
        }
        Ok(arguments)
    }

    pub(super) fn binary_operator(&self) -> Option<(String, u8)> {
        match &self.current().kind {
            TokenKind::Word(word) => match word.as_str() {
                "ou" => Some((word.clone(), 1)),
                "e" => Some((word.clone(), 2)),
                "mod" => Some((word.clone(), 6)),
                _ => None,
            },
            TokenKind::Symbol(symbol) => match symbol.as_str() {
                "=" | "==" | "!=" => Some((symbol.clone(), 3)),
                "<" | "<=" | ">" | ">=" => Some((symbol.clone(), 4)),
                "+" | "-" => Some((symbol.clone(), 5)),
                "*" | "/" | "\\" | "%" => Some((symbol.clone(), 6)),
                _ => None,
            },
            _ => None,
        }
    }
}
