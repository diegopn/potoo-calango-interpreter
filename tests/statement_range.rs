use potoo_calango_interpreter::statement_range;

#[test]
fn selects_the_invalid_statement_without_touching_literals_or_comments() {
    let source = "algoritmo teste;\nprincipal\nescreval(\"ação; // literal\"); /* ; */ @; escreva(2);\nfimPrincipal";
    let column = source
        .lines()
        .nth(2)
        .unwrap()
        .chars()
        .position(|c| c == '@')
        .unwrap()
        + 1;
    let range = statement_range(source, 3, column).unwrap();
    assert_eq!(&source[range], "@;");
}

#[test]
fn groups_nested_arguments_and_rejects_unbalanced_source() {
    let source = "escreval(1, (2 + @)); escreva(3);";
    let column = source.chars().position(|c| c == '@').unwrap() + 1;
    assert_eq!(
        &source[statement_range(source, 1, column).unwrap()],
        "escreval(1, (2 + @));"
    );
    assert!(statement_range("escreval(\n  1", 2, 3).is_none());
    assert!(statement_range(source, 0, 1).is_none());
}
