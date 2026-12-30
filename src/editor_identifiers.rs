use crate::ast::{Program, Statement, StatementKind};

/// Names declared by the parsed program, in source traversal order.
pub fn editor_identifiers(program: &Program) -> Vec<String> {
    fn add(names: &mut Vec<String>, name: &str) {
        if !names.iter().any(|existing| existing == name) {
            names.push(name.to_owned());
        }
    }
    fn collect(statements: &[Statement], names: &mut Vec<String>) {
        for statement in statements {
            match &statement.kind {
                StatementKind::Declare(declarations) => {
                    for declaration in declarations {
                        add(names, &declaration.name);
                    }
                }
                StatementKind::If {
                    branches,
                    otherwise,
                } => {
                    for (_, body) in branches {
                        collect(body, names);
                    }
                    collect(otherwise, names);
                }
                StatementKind::While { body, .. } | StatementKind::DoWhile { body, .. } => {
                    collect(body, names)
                }
                StatementKind::For { variable, body, .. } => {
                    add(names, variable);
                    collect(body, names);
                }
                StatementKind::Choose {
                    cases, otherwise, ..
                } => {
                    for (_, body) in cases {
                        collect(body, names);
                    }
                    collect(otherwise, names);
                }
                _ => {}
            }
        }
    }
    let mut names = Vec::new();
    for routine in &program.routines {
        add(&mut names, &routine.name);
        for parameter in &routine.parameters {
            add(&mut names, &parameter.name);
        }
        collect(&routine.body, &mut names);
    }
    collect(&program.main, &mut names);
    names
}
