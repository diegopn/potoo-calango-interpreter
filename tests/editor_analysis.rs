use potoo_calango_interpreter::{
    EditorConstruct, editor_line, editor_unclosed_comment_line, parse,
};

#[test]
fn distinguishes_input_statements_from_unrecognized_calls() {
    let source = "algoritmo teste;\nprincipal\ninteiro x;\nleia(x);\nx = leia();\nescreval(x);\nfimPrincipal";
    let program = parse(source).unwrap();
    assert_eq!(
        editor_line(&program, source, 1).unwrap().construct,
        EditorConstruct::Program
    );
    assert_eq!(
        editor_line(&program, source, 3).unwrap().variables[0].type_name,
        "inteiro"
    );
    assert_eq!(
        editor_line(&program, source, 4).unwrap().construct,
        EditorConstruct::Input
    );
    assert_eq!(
        editor_line(&program, source, 5).unwrap().construct,
        EditorConstruct::Assignment
    );
    assert_eq!(
        editor_line(&program, source, 6).unwrap().construct,
        EditorConstruct::Output
    );
}

#[test]
fn unfinished_block_comments_follow_native_lexing() {
    assert_eq!(
        editor_unclosed_comment_line("escreva(\"/*\" ); // /*\n/* aberto"),
        Some(2)
    );
    assert_eq!(editor_unclosed_comment_line("// /*"), None);
}

#[test]
fn identifiers_keep_first_traversal_order_across_scopes() {
    let source = "algoritmo teste;\nprocedimento externo()\ninteiro x;\nfimProcedimento\nprincipal\ninteiro x;\ninteiro y;\nfimPrincipal";
    let program = parse(source).unwrap();
    assert_eq!(
        potoo_calango_interpreter::editor_identifiers(&program),
        ["externo", "x", "y"]
    );
}
