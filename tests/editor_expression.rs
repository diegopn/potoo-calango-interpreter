use potoo_calango_interpreter::editor_expression;

#[test]
fn selects_native_expression_spans_and_targets() {
    let source = "algoritmo teste;\nprincipal\ninteiro dados[3], índice;\ndados[índice] = (1 + 2) * 3; escreval(\"ação\", dados[0]);\nse verdadeiro entao\nleia(índice);\nfimSe\nfimPrincipal";
    let assignment = editor_expression(source, 4, 1).unwrap();
    assert_eq!(assignment.target.as_deref(), Some("dados[índice]"));
    assert_eq!(assignment.text.as_deref(), Some("(1 + 2) * 3"));
    let column = source
        .lines()
        .nth(3)
        .unwrap()
        .split("escreval")
        .next()
        .unwrap()
        .chars()
        .count()
        + 1;
    let output = editor_expression(source, 4, column).unwrap();
    assert_eq!(output.text.as_deref(), Some("\"ação\", dados[0]"));
    assert_eq!(
        editor_expression(source, 5, 1).unwrap().text.as_deref(),
        Some("verdadeiro")
    );
    assert_eq!(
        editor_expression(source, 6, 1).unwrap().target.as_deref(),
        Some("índice")
    );
}

#[test]
fn rejects_invalid_source_and_unknown_positions() {
    assert!(editor_expression("algoritmo @", 1, 1).is_none());
    assert!(editor_expression("algoritmo teste; principal fimPrincipal", 1, 1).is_none());
}
