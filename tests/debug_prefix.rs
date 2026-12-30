use potoo_calango_interpreter::{complete_debug_prefix, parse};

#[test]
fn closes_only_conditionals_and_main_without_executing() {
    let prefix =
        "algoritmo teste;\nprincipal\nse verdadeiro entao\nse falso entao\nescreval(\"antes\");\n";
    let completed = complete_debug_prefix(prefix).unwrap();
    assert!(completed.ends_with("fimSe\nfimSe\nfimPrincipal"));
    assert!(parse(&completed).is_ok());
}

#[test]
fn rejects_open_loops_routines_and_incomplete_expressions() {
    for prefix in [
        "algoritmo teste;\nprincipal\ninteiro i;\npara (i de 1 ate 2 passo 1) faca\nescreva(i);\n",
        "algoritmo teste;\nprincipal\navisar();\nfimPrincipal\nprocedimento avisar()\nescreva(1);\n",
        "algoritmo teste;\nprincipal\nescreva(1 +",
    ] {
        assert!(complete_debug_prefix(prefix).is_none(), "{prefix}");
    }
}

#[test]
fn does_not_treat_literals_or_identifiers_as_blocks() {
    let prefix = "algoritmo teste;\nprincipal\ninteiro Se;\nSe = 1;\nescreval(\"fimSe\"); ";
    let completed = complete_debug_prefix(prefix).unwrap();
    assert!(completed.ends_with("fimPrincipal"));
    assert!(!completed.contains("fimSe\nfimSe"));
    assert!(parse(&completed).is_ok());
}

#[test]
fn empty_prefix_has_no_effects() {
    assert_eq!(complete_debug_prefix(""), Some(String::new()));
}
