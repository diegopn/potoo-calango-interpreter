use potoo_calango_interpreter::{ConstantIndexViolation, constant_index_violations};

#[test]
fn reports_only_literal_indices_in_known_dimensions() {
    let source = "algoritmo teste;\nprincipal\ninteiro dados[2][3], i;\nescreval(dados[-1][3]);\nescreval(dados[i][4]);\nescreval(dados[1][2]);\nfimPrincipal";
    let found = constant_index_violations(source);
    assert_eq!(
        found,
        vec![
            ConstantIndexViolation {
                name: "dados".into(),
                index: -1,
                lower_bound: 0,
                upper_bound: 1,
                line: 4,
                column: 10
            },
            ConstantIndexViolation {
                name: "dados".into(),
                index: 3,
                lower_bound: 0,
                upper_bound: 2,
                line: 4,
                column: 10
            },
            ConstantIndexViolation {
                name: "dados".into(),
                index: 4,
                lower_bound: 0,
                upper_bound: 2,
                line: 5,
                column: 10
            },
        ]
    );
}

#[test]
fn respects_shadowing_and_ignores_invalid_programs() {
    let source = "algoritmo teste;\nprocedimento exemplo(inteiro dados[4])\nescreval(dados[3]);\nfimProcedimento\nprincipal\ninteiro dados[2];\nescreval(dados[2]);\nfimPrincipal";
    let found = constant_index_violations(source);
    assert_eq!(found.len(), 1);
    assert_eq!((found[0].line, found[0].upper_bound), (7, 1));
    assert!(constant_index_violations("algoritmo @").is_empty());
}

#[test]
fn reports_only_direct_decision_literals() {
    use potoo_calango_interpreter::{ConstantCondition, constant_conditions};
    let source = "algoritmo teste;\nprincipal\nse verdadeiro entao\nescreva(1);\nfimSe\nse falso entao\nescreva(2);\nfimSe\nse 1 == 1 entao\nescreva(3);\nfimSe\nfimPrincipal";
    assert_eq!(
        constant_conditions(source),
        vec![
            ConstantCondition {
                value: true,
                line: 3,
                column: 4
            },
            ConstantCondition {
                value: false,
                line: 6,
                column: 4
            },
        ]
    );
    assert!(constant_conditions("algoritmo @").is_empty());
}

#[test]
fn does_not_guess_between_duplicate_declarations_in_one_scope() {
    let source = "algoritmo ambiguo;\nprincipal\ninteiro valores[3];\ninteiro valores[5];\nescreval(valores[6]);\nfimPrincipal";
    assert!(constant_index_violations(source).is_empty());
}
