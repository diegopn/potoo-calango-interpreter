use std::collections::{HashMap, HashSet};

use crate::ast::{Expression, ExpressionKind, Statement, StatementKind, Type};

/// A statically known index outside a declared array dimension.
/// Positions are one-based character positions of the array name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConstantIndexViolation {
    pub name: String,
    pub index: i64,
    pub lower_bound: i64,
    pub upper_bound: i64,
    pub line: usize,
    pub column: usize,
}

/// A direct boolean literal used as a decision condition.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConstantCondition {
    pub value: bool,
    pub line: usize,
    pub column: usize,
}

#[derive(Default)]
struct Inspection {
    indices: Vec<ConstantIndexViolation>,
    conditions: Vec<ConstantCondition>,
}

/// Reports only provable out-of-range integer literals in a valid program.
/// Unknown dimensions, dynamic indices and unresolved names are omitted.
pub fn constant_index_violations(source: &str) -> Vec<ConstantIndexViolation> {
    inspect(source).indices
}

/// Returns direct boolean conditions in decisions in a valid program.
pub fn constant_conditions(source: &str) -> Vec<ConstantCondition> {
    inspect(source).conditions
}

fn inspect(source: &str) -> Inspection {
    let Ok(program) = crate::parse(source) else {
        return Inspection::default();
    };
    let mut inspection = Inspection::default();
    let mut globals = HashMap::new();
    inspect_block(&program.main, &mut globals, &mut inspection);
    for routine in &program.routines {
        let mut scope = globals.clone();
        let mut parameters = HashSet::new();
        for parameter in &routine.parameters {
            let ty = parameters
                .insert(parameter.name.clone())
                .then(|| parameter.ty.clone());
            scope.insert(parameter.name.clone(), ty);
        }
        inspect_block(&routine.body, &mut scope, &mut inspection);
    }
    inspection
        .indices
        .sort_by_key(|item| (item.line, item.column));
    inspection
        .conditions
        .sort_by_key(|item| (item.line, item.column));
    inspection
}

fn inspect_block(
    statements: &[Statement],
    scope: &mut HashMap<String, Option<Type>>,
    inspection: &mut Inspection,
) {
    let mut declarations_in_block = HashSet::new();
    for statement in statements {
        match &statement.kind {
            StatementKind::Declare(declarations) => {
                for declaration in declarations {
                    let ty = declarations_in_block
                        .insert(declaration.name.clone())
                        .then(|| declaration.ty.clone());
                    scope.insert(declaration.name.clone(), ty);
                }
            }
            StatementKind::Assign { target, value } => {
                inspect_expression(target, scope, inspection);
                inspect_expression(value, scope, inspection);
            }
            StatementKind::Write { values, .. }
            | StatementKind::Read {
                targets: values, ..
            }
            | StatementKind::Call {
                arguments: values, ..
            } => {
                for value in values {
                    inspect_expression(value, scope, inspection);
                }
            }
            StatementKind::If {
                branches,
                otherwise,
            } => {
                for (condition, body) in branches {
                    if let ExpressionKind::Logical(value) = condition.kind {
                        inspection.conditions.push(ConstantCondition {
                            value,
                            line: condition.line,
                            column: condition.column,
                        });
                    }
                    inspect_expression(condition, scope, inspection);
                    inspect_block(body, &mut scope.clone(), inspection);
                }
                inspect_block(otherwise, &mut scope.clone(), inspection);
            }
            StatementKind::While { condition, body }
            | StatementKind::DoWhile { condition, body } => {
                inspect_expression(condition, scope, inspection);
                inspect_block(body, &mut scope.clone(), inspection);
            }
            StatementKind::For {
                start,
                end,
                step,
                body,
                ..
            } => {
                for expression in [start, end, step] {
                    inspect_expression(expression, scope, inspection);
                }
                inspect_block(body, &mut scope.clone(), inspection);
            }
            StatementKind::Choose {
                value,
                cases,
                otherwise,
            } => {
                inspect_expression(value, scope, inspection);
                for (case, body) in cases {
                    inspect_expression(case, scope, inspection);
                    inspect_block(body, &mut scope.clone(), inspection);
                }
                inspect_block(otherwise, &mut scope.clone(), inspection);
            }
            StatementKind::Return(Some(value)) => inspect_expression(value, scope, inspection),
            StatementKind::Return(None) | StatementKind::Break | StatementKind::ClearScreen => {}
        }
    }
}

fn inspect_expression(
    expression: &Expression,
    scope: &HashMap<String, Option<Type>>,
    inspection: &mut Inspection,
) {
    match &expression.kind {
        ExpressionKind::Index(..) => {
            let mut base = expression;
            let mut indices = Vec::new();
            while let ExpressionKind::Index(array, index) = &base.kind {
                indices.push(index.as_ref());
                base = array;
            }
            indices.reverse();
            if let ExpressionKind::Variable(name) = &base.kind {
                if let Some(Some(Type::Array(_, dimensions))) = scope.get(name) {
                    for (index, dimension) in indices.iter().zip(dimensions) {
                        let Some(upper_bound) =
                            dimension.and_then(|size| i64::try_from(size).ok()?.checked_sub(1))
                        else {
                            continue;
                        };
                        if let Some(value) = integer_literal(index)
                            && !(0..=upper_bound).contains(&value)
                        {
                            inspection.indices.push(ConstantIndexViolation {
                                name: name.clone(),
                                index: value,
                                lower_bound: 0,
                                upper_bound,
                                line: base.line,
                                column: base.column,
                            });
                        }
                    }
                }
            } else {
                inspect_expression(base, scope, inspection);
            }
            for index in indices {
                inspect_expression(index, scope, inspection);
            }
        }
        ExpressionKind::Call { arguments, .. } => {
            for argument in arguments {
                inspect_expression(argument, scope, inspection);
            }
        }
        ExpressionKind::Unary { operand, .. } => inspect_expression(operand, scope, inspection),
        ExpressionKind::Binary { left, right, .. } => {
            inspect_expression(left, scope, inspection);
            inspect_expression(right, scope, inspection);
        }
        ExpressionKind::Formatted { value, .. } => inspect_expression(value, scope, inspection),
        _ => {}
    }
}

fn integer_literal(expression: &Expression) -> Option<i64> {
    match &expression.kind {
        ExpressionKind::Integer(value) => Some(*value),
        ExpressionKind::Unary { operator, operand } if operator == "-" => {
            integer_literal(operand)?.checked_neg()
        }
        _ => None,
    }
}
