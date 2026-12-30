mod control;
mod declarations;
mod expressions;

use crate::ast::{
    Expression, ExpressionKind, Parameter, Program, Routine, Statement, StatementKind, Type,
    VariableDeclaration,
};
use crate::lexer::{self, Token, TokenKind};
use crate::{Diagnostic, DiagnosticKind, ExecutionOptions};

pub fn parse(source: &str) -> Result<Program, Vec<Diagnostic>> {
    parse_with_options(source, ExecutionOptions::default())
}

pub fn parse_with_options(
    source: &str,
    options: ExecutionOptions,
) -> Result<Program, Vec<Diagnostic>> {
    let tokens = lexer::lex(source)?;
    Parser::new(tokens, options.max_parse_depth).program()
}

/// Completes only conditionals and the main block in an executable debug prefix.
/// Open loops, routines and incomplete expressions are rejected. This parses source
/// without executing it or invoking a host.
pub fn complete_debug_prefix(prefix: &str) -> Option<String> {
    if prefix.trim().is_empty() {
        return Some(String::new());
    }
    let tokens = lexer::lex(prefix).ok()?;
    let mut parser = Parser::new(tokens, ExecutionOptions::default().max_parse_depth);
    parser.debug_prefix = true;
    parser.program().ok()?;
    let mut completed = prefix.to_owned();
    for word in parser.closed_words {
        if !completed.ends_with(['\n', '\r']) {
            completed.push('\n');
        }
        completed.push_str(&word);
    }
    parse(&completed).ok()?;
    Some(completed)
}

struct Parser {
    tokens: Vec<Token>,
    index: usize,
    max_depth: usize,
    depth: usize,
    debug_prefix: bool,
    closed_words: Vec<String>,
    expression_ranges: Option<std::collections::HashMap<(usize, usize), std::ops::Range<usize>>>,
}

impl Parser {
    fn new(tokens: Vec<Token>, max_depth: usize) -> Self {
        Self {
            tokens,
            index: 0,
            max_depth: max_depth.clamp(1, 64),
            depth: 0,
            debug_prefix: false,
            closed_words: Vec::new(),
            expression_ranges: None,
        }
    }

    fn program(&mut self) -> Result<Program, Vec<Diagnostic>> {
        self.expect_word("algoritmo")?;
        let (name, _, _) = self.expect_identifier()?;
        self.expect_symbol(";")?;

        let mut main = None;
        let mut routines = Vec::new();
        while !self.is_end() {
            if self.match_word("principal") {
                if main.is_some() {
                    return Err(vec![
                        self.error("o algoritmo contém mais de um bloco principal"),
                    ]);
                }
                main = Some(self.body(&["fimPrincipal"])?);
                self.expect_word("fimPrincipal")?;
            } else if self.check_word("funcao") || self.check_word("procedimento") {
                let routine = self.routine()?;
                if routines
                    .iter()
                    .any(|known: &Routine| known.name == routine.name)
                {
                    return Err(vec![
                        self.error(format!("a rotina '{}' já foi declarada", routine.name)),
                    ]);
                }
                routines.push(routine);
            } else if self.match_symbol(";") {
                continue;
            } else {
                return Err(vec![self.error(
                    "esperado 'principal', 'funcao' ou 'procedimento' após o cabeçalho",
                )]);
            }
        }
        let Some(main) = main else {
            return Err(vec![
                self.error("o algoritmo precisa de um bloco 'principal'"),
            ]);
        };
        Ok(Program {
            name,
            main,
            routines,
        })
    }

    fn body(&mut self, terminators: &[&str]) -> Result<Vec<Statement>, Vec<Diagnostic>> {
        let mut statements = Vec::new();
        while !self.is_end() && !terminators.iter().any(|word| self.check_word(word)) {
            if self.match_symbol(";") {
                continue;
            }
            statements.push(self.statement()?);
        }
        if self.is_end() {
            if self.debug_prefix
                && terminators
                    .iter()
                    .any(|word| matches!(*word, "fimSe" | "fimPrincipal"))
            {
                return Ok(statements);
            }
            return Err(vec![self.error(format!(
                "esperado {} antes do fim do arquivo",
                terminators.join(" ou ")
            ))]);
        }
        Ok(statements)
    }

    fn statement(&mut self) -> Result<Statement, Vec<Diagnostic>> {
        self.depth += 1;
        if self.depth > self.max_depth {
            self.depth -= 1;
            return Err(vec![
                self.error("blocos aninhados excedem o limite de profundidade"),
            ]);
        }
        let result = self.statement_inner();
        self.depth -= 1;
        result
    }

    fn statement_inner(&mut self) -> Result<Statement, Vec<Diagnostic>> {
        let start = self.current().clone();
        let kind = if self.is_type_word() {
            StatementKind::Declare(self.declaration()?)
        } else if let TokenKind::Word(word) = &self.current().kind
            && let Some(newline) = crate::editor_output_line_break(word)
        {
            self.advance();
            StatementKind::Write {
                newline,
                values: self.expression_arguments()?,
            }
        } else if self.match_word("leia") {
            StatementKind::Read {
                targets: self.expression_arguments()?,
                character_only: false,
            }
        } else if self.match_word("leiaCaracter") {
            let targets = self.expression_arguments()?;
            if targets.len() != 1 {
                return Err(vec![Diagnostic::new(
                    DiagnosticKind::Syntax,
                    "'leiaCaracter' exige exatamente um destino",
                    start.line,
                    start.column,
                )]);
            }
            StatementKind::Read {
                targets,
                character_only: true,
            }
        } else if self.match_word("limpaTela") {
            self.empty_call_arguments()?;
            self.expect_symbol(";")?;
            StatementKind::ClearScreen
        } else if self.match_word("se") {
            self.if_statement()?
        } else if self.match_word("enquanto") {
            self.while_statement()?
        } else if self.match_word("faca") {
            self.do_while_statement()?
        } else if self.match_word("para") {
            self.for_statement()?
        } else if self.match_word("escolha") {
            self.choose_statement()?
        } else if self.match_word("interrompa") {
            self.expect_symbol(";")?;
            StatementKind::Break
        } else if self.match_word("retorna") {
            let value = if self.check_symbol(";") {
                None
            } else {
                Some(self.expression()?)
            };
            self.expect_symbol(";")?;
            StatementKind::Return(value)
        } else {
            self.assignment_or_call()?
        };
        Ok(Statement {
            kind,
            line: start.line,
            column: start.column,
        })
    }

    fn assignment_or_call(&mut self) -> Result<StatementKind, Vec<Diagnostic>> {
        let start = self.current().range.start;
        let (name, line, column) = self.expect_identifier()?;
        let target = Expression {
            kind: ExpressionKind::Variable(name.clone()),
            line,
            column,
        };
        if self.check_symbol("(") {
            self.expect_symbol("(")?;
            let arguments = self.call_arguments()?;
            self.expect_symbol(";")?;
            return Ok(StatementKind::Call { name, arguments });
        }
        let mut target = target;
        while self.match_symbol("[") {
            let index = self.expression()?;
            self.expect_symbol("]")?;
            target = self.checked_expression(Expression {
                kind: ExpressionKind::Index(Box::new(target), Box::new(index)),
                line,
                column,
            })?;
        }
        let end = self.previous().range.end;
        if let Some(ranges) = &mut self.expression_ranges {
            ranges.insert((line, column), start..end);
        }
        self.expect_symbol("=")?;
        let value = self.expression()?;
        self.expect_symbol(";")?;
        Ok(StatementKind::Assign { target, value })
    }

    fn is_type_word(&self) -> bool {
        ["inteiro", "real", "logico", "caracter", "texto"]
            .iter()
            .any(|word| self.check_word(word))
    }

    fn expect_identifier(&mut self) -> Result<(String, usize, usize), Vec<Diagnostic>> {
        let token = self.advance().clone();
        if let TokenKind::Word(name) = token.kind {
            Ok((name, token.line, token.column))
        } else {
            Err(vec![Diagnostic::new(
                DiagnosticKind::Syntax,
                "esperado um identificador",
                token.line,
                token.column,
            )])
        }
    }

    fn expect_word(&mut self, word: &str) -> Result<(), Vec<Diagnostic>> {
        if self.match_word(word) {
            Ok(())
        } else if self.debug_prefix && self.is_end() && matches!(word, "fimSe" | "fimPrincipal") {
            self.closed_words.push(word.to_owned());
            Ok(())
        } else {
            Err(vec![self.error(format!("esperado '{word}'"))])
        }
    }

    fn expect_symbol(&mut self, symbol: &str) -> Result<(), Vec<Diagnostic>> {
        if self.match_symbol(symbol) {
            Ok(())
        } else {
            Err(vec![self.error(format!("esperado '{symbol}'"))])
        }
    }

    fn match_word(&mut self, word: &str) -> bool {
        if self.check_word(word) {
            self.advance();
            true
        } else {
            false
        }
    }

    fn match_symbol(&mut self, symbol: &str) -> bool {
        if self.check_symbol(symbol) {
            self.advance();
            true
        } else {
            false
        }
    }

    fn check_word(&self, word: &str) -> bool {
        self.current().is_word(word)
    }

    fn check_symbol(&self, symbol: &str) -> bool {
        self.current().is_symbol(symbol)
    }

    fn current(&self) -> &Token {
        self.tokens
            .get(self.index)
            .unwrap_or_else(|| self.tokens.last().expect("lexer always emits EOF"))
    }

    fn previous(&self) -> &Token {
        self.tokens
            .get(self.index.saturating_sub(1))
            .unwrap_or_else(|| self.current())
    }

    fn advance(&mut self) -> &Token {
        if !self.is_end() {
            self.index += 1;
        }
        self.previous()
    }

    fn is_end(&self) -> bool {
        matches!(self.current().kind, TokenKind::End)
    }

    fn error(&self, message: impl Into<String>) -> Diagnostic {
        Diagnostic::new(
            DiagnosticKind::Syntax,
            message,
            self.current().line,
            self.current().column,
        )
    }
}

// The editor needs original expression text, including grouping and whitespace.
// The regular parser does not allocate the optional range table.
pub(crate) fn parse_with_expression_ranges(
    source: &str,
) -> Option<(
    Program,
    std::collections::HashMap<(usize, usize), std::ops::Range<usize>>,
)> {
    let tokens = lexer::lex(source).ok()?;
    let mut parser = Parser::new(tokens, ExecutionOptions::default().max_parse_depth);
    parser.expression_ranges = Some(std::collections::HashMap::new());
    let program = parser.program().ok()?;
    Some((program, parser.expression_ranges?))
}
