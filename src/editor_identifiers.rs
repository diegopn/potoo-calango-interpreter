use crate::ast::{Program, Statement, StatementKind};

/// Names declared by the parsed program, in source traversal order.
pub fn editor_identifiers(program: &Program) -> Vec<String> {
    fn add<'a>(
        names: &mut Vec<String>,
        seen: &mut std::collections::HashSet<&'a str>,
        name: &'a str,
    ) {
        if seen.insert(name) {
            names.push(name.to_owned());
        }
    }
    fn collect<'a>(
        statements: &'a [Statement],
        names: &mut Vec<String>,
        seen: &mut std::collections::HashSet<&'a str>,
    ) {
        for statement in statements {
            match &statement.kind {
                StatementKind::Declare(declarations) => {
                    for declaration in declarations {
                        add(names, seen, &declaration.name);
                    }
                }
                StatementKind::If {
                    branches,
                    otherwise,
                } => {
                    for (_, body) in branches {
                        collect(body, names, seen);
                    }
                    collect(otherwise, names, seen);
                }
                StatementKind::While { body, .. } | StatementKind::DoWhile { body, .. } => {
                    collect(body, names, seen)
                }
                StatementKind::For { variable, body, .. } => {
                    add(names, seen, variable);
                    collect(body, names, seen);
                }
                StatementKind::Choose {
                    cases, otherwise, ..
                } => {
                    for (_, body) in cases {
                        collect(body, names, seen);
                    }
                    collect(otherwise, names, seen);
                }
                _ => {}
            }
        }
    }
    let mut names = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for routine in &program.routines {
        add(&mut names, &mut seen, &routine.name);
        for parameter in &routine.parameters {
            add(&mut names, &mut seen, &parameter.name);
        }
        collect(&routine.body, &mut names, &mut seen);
    }
    collect(&program.main, &mut names, &mut seen);
    names
}
