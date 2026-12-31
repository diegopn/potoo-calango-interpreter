use crate::ast::*;

/// Structural information about a source line for editors and learning tools.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditorConstruct {
    Program,
    Function,
    Procedure,
    VariableDeclaration,
    Assignment,
    Call,
    MethodCall,
    Import,
    Input,
    Output,
    Decision,
    Loop,
    Return,
    Unrecognized,
    Other,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditorCall {
    pub receiver: Option<String>,
    pub member: String,
    pub arguments: Vec<String>,
    pub library: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EditorDimension {
    pub lower_bound: Option<i64>,
    pub upper_bound: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditorSymbol {
    pub name: String,
    pub type_name: String,
    pub is_constant: bool,
    pub by_reference: bool,
    pub dimensions: Vec<EditorDimension>,
    pub initializer: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditorLineAnalysis {
    pub line: usize,
    pub column: usize,
    pub construct: EditorConstruct,
    pub name: Option<String>,
    pub return_type: Option<String>,
    pub parameters: Vec<EditorSymbol>,
    pub variables: Vec<EditorSymbol>,
    pub call: Option<EditorCall>,
}

/// Inspects a line of a parsed program using the interpreter's syntax tree.
pub fn editor_line(program: &Program, source: &str, line: usize) -> Option<EditorLineAnalysis> {
    // The header is the first native token, including after comments.
    if crate::lexer::first_for_editor(source)
        .as_ref()
        .is_some_and(|token| token.line == line && token.is_word("algoritmo"))
    {
        return Some(empty_analysis(line, 1, EditorConstruct::Program));
    }
    for routine in &program.routines {
        if routine.line == line {
            return Some(analyze_routine(routine));
        }
        if let Some(analysis) = analyze_statements(source, &routine.body, line) {
            return Some(analysis);
        }
    }
    analyze_statements(source, &program.main, line)
}

fn analyze_routine(routine: &Routine) -> EditorLineAnalysis {
    EditorLineAnalysis {
        line: routine.line,
        column: routine.column,
        construct: if routine.return_type.is_some() {
            EditorConstruct::Function
        } else {
            EditorConstruct::Procedure
        },
        name: Some(routine.name.clone()),
        return_type: routine.return_type.as_ref().map(type_name),
        parameters: routine.parameters.iter().map(source_parameter).collect(),
        variables: Vec::new(),
        call: None,
    }
}

fn analyze_statements(
    source: &str,
    statements: &[Statement],
    line: usize,
) -> Option<EditorLineAnalysis> {
    for statement in statements {
        if statement.line == line {
            let mut analysis =
                empty_analysis(line, statement.column, EditorConstruct::Unrecognized);
            match &statement.kind {
                StatementKind::Declare(variables) => {
                    analysis.construct = EditorConstruct::VariableDeclaration;
                    analysis.variables = variables.iter().map(source_variable).collect();
                }
                StatementKind::Assign { target, value } => {
                    analysis.construct = EditorConstruct::Assignment;
                    analysis.name = expression_name(target);
                    analysis.call = expression_call(source, value);
                }
                StatementKind::Write { newline, .. } => {
                    analysis.construct = EditorConstruct::Output;
                    analysis.name = Some(if *newline { "escreval" } else { "escreva" }.to_owned());
                }
                StatementKind::Read { character_only, .. } => {
                    analysis.construct = EditorConstruct::Input;
                    analysis.name = Some(
                        if *character_only {
                            "leiaCaracter"
                        } else {
                            "leia"
                        }
                        .to_owned(),
                    );
                }
                StatementKind::If { .. } => {
                    analysis.construct = EditorConstruct::Decision;
                    analysis.name = Some("se".to_owned());
                }
                StatementKind::Choose { .. } => {
                    analysis.construct = EditorConstruct::Decision;
                    analysis.name = Some("escolha".to_owned());
                }
                StatementKind::While { .. }
                | StatementKind::DoWhile { .. }
                | StatementKind::For { .. } => {
                    analysis.construct = EditorConstruct::Loop;
                    analysis.name = Some(
                        match &statement.kind {
                            StatementKind::While { .. } => "enquanto",
                            StatementKind::DoWhile { .. } => "faca",
                            _ => "para",
                        }
                        .to_owned(),
                    );
                }
                StatementKind::Call { name, .. } => {
                    analysis.construct = EditorConstruct::Call;
                    analysis.call = Some(EditorCall {
                        receiver: None,
                        member: name.clone(),
                        arguments: crate::call_arguments(source, line, statement.column),
                        library: None,
                    });
                }
                StatementKind::Return(_) => analysis.construct = EditorConstruct::Return,
                StatementKind::Break | StatementKind::ClearScreen => {}
            }
            if analysis.construct != EditorConstruct::Unrecognized {
                return Some(analysis);
            }
        }

        let nested = match &statement.kind {
            StatementKind::If {
                branches,
                otherwise,
            } => branches
                .iter()
                .find_map(|(_, body)| analyze_statements(source, body, line))
                .or_else(|| analyze_statements(source, otherwise, line)),
            StatementKind::While { body, .. }
            | StatementKind::DoWhile { body, .. }
            | StatementKind::For { body, .. } => analyze_statements(source, body, line),
            StatementKind::Choose {
                cases, otherwise, ..
            } => cases
                .iter()
                .find_map(|(_, body)| analyze_statements(source, body, line))
                .or_else(|| analyze_statements(source, otherwise, line)),
            _ => None,
        };
        if nested.is_some() {
            return nested;
        }
    }
    None
}

fn source_variable(variable: &VariableDeclaration) -> EditorSymbol {
    let (scalar, dimensions) = match &variable.ty {
        Type::Array(inner, sizes) => (
            inner.scalar(),
            sizes
                .iter()
                .map(|size| EditorDimension {
                    lower_bound: Some(0),
                    upper_bound: size.and_then(|size| i64::try_from(size).ok()?.checked_sub(1)),
                })
                .collect(),
        ),
        ty => (ty.scalar(), Vec::new()),
    };
    EditorSymbol {
        name: variable.name.clone(),
        type_name: type_name(scalar),
        is_constant: false,
        by_reference: false,
        dimensions,
        initializer: None,
    }
}

fn source_parameter(parameter: &Parameter) -> EditorSymbol {
    let (scalar, dimensions) = match &parameter.ty {
        Type::Array(inner, sizes) => (
            inner.scalar(),
            sizes
                .iter()
                .map(|size| EditorDimension {
                    lower_bound: Some(0),
                    upper_bound: size.and_then(|size| i64::try_from(size).ok()?.checked_sub(1)),
                })
                .collect(),
        ),
        ty => (ty.scalar(), Vec::new()),
    };
    EditorSymbol {
        name: parameter.name.clone(),
        type_name: type_name(scalar),
        is_constant: false,
        by_reference: parameter.by_reference,
        dimensions,
        initializer: None,
    }
}

fn expression_name(expression: &Expression) -> Option<String> {
    match &expression.kind {
        ExpressionKind::Variable(name) => Some(name.clone()),
        ExpressionKind::Index(target, _) => expression_name(target),
        _ => None,
    }
}

fn expression_call(source: &str, expression: &Expression) -> Option<EditorCall> {
    match &expression.kind {
        ExpressionKind::Call { name, .. } => Some(EditorCall {
            receiver: None,
            member: name.clone(),
            arguments: crate::call_arguments(source, expression.line, expression.column),
            library: None,
        }),
        ExpressionKind::Binary { left, right, .. } => {
            expression_call(source, left).or_else(|| expression_call(source, right))
        }
        ExpressionKind::Unary { operand, .. }
        | ExpressionKind::Formatted { value: operand, .. } => expression_call(source, operand),
        ExpressionKind::Index(left, right) => {
            expression_call(source, left).or_else(|| expression_call(source, right))
        }
        _ => None,
    }
}

fn type_name(data_type: &Type) -> String {
    match data_type.scalar() {
        Type::Integer => "inteiro".to_owned(),
        Type::Real => "real".to_owned(),
        Type::Logical => "lógico".to_owned(),
        Type::Character => "caractere".to_owned(),
        Type::Text => "texto".to_owned(),
        Type::Array(_, _) => "vetor".to_owned(),
    }
}

fn empty_analysis(line: usize, column: usize, construct: EditorConstruct) -> EditorLineAnalysis {
    EditorLineAnalysis {
        line,
        column,
        construct,
        name: None,
        return_type: None,
        parameters: Vec::new(),
        variables: Vec::new(),
        call: None,
    }
}
