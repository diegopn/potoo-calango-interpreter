use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::ast::{
    Expression, ExpressionKind, Routine, Statement, StatementKind, Type, VariableDeclaration,
};
use crate::parser::parse_with_options;
use crate::value::Value;
use crate::{
    ControlAction, DataType, Diagnostic, DiagnosticKind, ExecutionEvent, ExecutionOptions,
    InputPrompt, PauseReason, RuntimeIo, SourceLocation, VariableSnapshot,
};

mod builtins;
mod expressions;
mod functions;
mod input;
mod state;
mod statements;
mod variables;

use input::{data_type, parse_input};
use variables::coerce;

type Cell = Rc<RefCell<Value>>;

#[derive(Clone)]
struct Binding {
    ty: Type,
    cell: Cell,
}

enum Flow {
    Continue,
    Break,
    Return(Option<Value>),
    Stop,
}

pub fn execute(source: &str, io: &mut dyn RuntimeIo) -> Result<(), Vec<Diagnostic>> {
    execute_with_options(source, io, ExecutionOptions::default())
}

pub fn execute_with_options(
    source: &str,
    io: &mut dyn RuntimeIo,
    options: ExecutionOptions,
) -> Result<(), Vec<Diagnostic>> {
    let program = parse_with_options(source, options)?;
    let mut interpreter = Interpreter::new(io, options, &program.routines);
    match interpreter.block(&program.main) {
        Ok(Flow::Continue) => Ok(()),
        Ok(Flow::Stop) => Ok(()),
        Ok(Flow::Break) => Err(vec![interpreter.error("'interrompa' sem laço", 1, 1)]),
        Ok(Flow::Return(_)) => Err(vec![interpreter.error(
            "'retorna' fora de uma função",
            1,
            1,
        )]),
        Err(_) if interpreter.stopped => Ok(()),
        Err(error) => Err(vec![error]),
    }
}

struct Interpreter<'a> {
    io: &'a mut dyn RuntimeIo,
    options: ExecutionOptions,
    routines: HashMap<&'a str, &'a Routine>,
    scopes: Vec<HashMap<String, Binding>>,
    steps: u64,
    output_bytes: usize,
    calls: usize,
    loop_depth: usize,
    stepping: bool,
    stopped: bool,
    random_state: u64,
}

impl<'a> Interpreter<'a> {
    fn new(io: &'a mut dyn RuntimeIo, options: ExecutionOptions, routines: &'a [Routine]) -> Self {
        Self {
            io,
            options,
            routines: routines
                .iter()
                .map(|routine| (routine.name.as_str(), routine))
                .collect(),
            scopes: vec![HashMap::new()],
            steps: 0,
            output_bytes: 0,
            calls: 0,
            loop_depth: 0,
            stepping: false,
            stopped: false,
            random_state: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0x9e37_79b9_7f4a_7c15, |duration| duration.as_nanos() as u64),
        }
    }
}

impl<'a> Interpreter<'a> {
    fn error(&self, message: impl Into<String>, line: usize, column: usize) -> Diagnostic {
        Diagnostic::new(DiagnosticKind::Runtime, message, line, column)
    }

    fn error_at(&self, message: impl Into<String>, at: &impl Location) -> Diagnostic {
        self.error(message, at.line(), at.column())
    }

    fn runtime_error(&self, message: impl Into<String>, statement: &Statement) -> Diagnostic {
        self.error(message, statement.line, statement.column)
    }

    fn runtime_error_at(&self, message: impl Into<String>, expression: &Expression) -> Diagnostic {
        self.error(message, expression.line, expression.column)
    }

    fn type_error(&self, message: impl Into<String>, statement: &Statement) -> Diagnostic {
        Diagnostic::new(
            DiagnosticKind::Type,
            message,
            statement.line,
            statement.column,
        )
    }

    fn type_error_at(&self, message: impl Into<String>, expression: &Expression) -> Diagnostic {
        Diagnostic::new(
            DiagnosticKind::Type,
            message,
            expression.line,
            expression.column,
        )
    }
}

trait Location {
    fn line(&self) -> usize;
    fn column(&self) -> usize;
}

impl Location for Expression {
    fn line(&self) -> usize {
        self.line
    }
    fn column(&self) -> usize {
        self.column
    }
}

impl Location for Statement {
    fn line(&self) -> usize {
        self.line
    }
    fn column(&self) -> usize {
        self.column
    }
}
