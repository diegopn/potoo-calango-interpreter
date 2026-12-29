use std::collections::VecDeque;

use potoo_calango_interpreter::{
    ControlAction, DataType, DiagnosticKind, ExecutionEvent, ExecutionOptions, InputPrompt,
    RuntimeIo, execute, execute_with_options, parse,
};

#[derive(Default)]
struct TestIo {
    output: String,
    inputs: VecDeque<String>,
    input_requests: usize,
    input_types: Vec<DataType>,
    stop_at_line: Option<usize>,
    stop_sent: bool,
    stop_on_poll: Option<usize>,
    stop_polls: usize,
}

impl RuntimeIo for TestIo {
    fn write(&mut self, text: &str) {
        self.output.push_str(text);
    }

    fn read_line(&mut self, prompt: &InputPrompt) -> Result<String, String> {
        self.input_requests += 1;
        self.input_types.push(prompt.data_type);
        self.inputs
            .pop_front()
            .ok_or_else(|| "unexpected input request".to_owned())
    }

    fn is_debugging(&self) -> bool {
        self.stop_at_line.is_some()
    }

    fn should_stop(&mut self) -> bool {
        self.stop_polls += 1;
        self.stop_on_poll == Some(self.stop_polls)
    }

    fn on_execution_event(&mut self, event: &ExecutionEvent) -> Result<ControlAction, String> {
        if self.stop_at_line == Some(event.location.line) && !self.stop_sent {
            self.stop_sent = true;
            Ok(ControlAction::Stop)
        } else {
            Ok(ControlAction::Continue)
        }
    }
}

fn source(main: &str) -> String {
    format!("algoritmo teste;\nprincipal\n{main}\nfimPrincipal\n")
}

#[test]
fn copia_extracts_an_inclusive_utf16_subrange() {
    let mut io = TestIo::default();

    execute(&source("escreval(copia(\"A😀B\", 3, 3));"), &mut io).unwrap();

    assert_eq!(io.output, "B\n");
}

#[test]
fn copia_rejects_a_subrange_that_splits_a_unicode_character() {
    let diagnostics = execute(
        &source("escreval(copia(\"😀\", 0, 0));"),
        &mut TestIo::default(),
    )
    .unwrap_err();

    assert!(
        diagnostics[0]
            .message
            .contains("divide um caractere Unicode")
    );
}

#[test]
fn copia_rejects_an_end_position_outside_the_text() {
    let diagnostics = execute(
        &source("escreval(copia(\"A\", 1, 1));"),
        &mut TestIo::default(),
    )
    .unwrap_err();

    assert!(
        diagnostics[0]
            .message
            .contains("posição final fora dos limites")
    );
}

#[test]
fn pi_is_available_without_arguments() {
    let mut io = TestIo::default();

    execute(&source("escreval(pi());"), &mut io).unwrap();

    assert_eq!(io.output, format!("{}\n", std::f64::consts::PI));
}

#[test]
fn leia_caracter_accepts_one_character_target() {
    let mut io = TestIo {
        inputs: ["z".to_owned()].into(),
        ..TestIo::default()
    };

    execute(
        &source("caracter c;\nleiaCaracter(c);\nescreval(c);"),
        &mut io,
    )
    .unwrap();

    assert_eq!(io.output, "z\n");
    assert_eq!(io.input_requests, 1);
}

#[test]
fn leia_caracter_rejects_multiple_targets() {
    let result = parse(&source("caracter a;\ncaracter b;\nleiaCaracter(a, b);"));

    let diagnostics = result.unwrap_err();
    assert_eq!(diagnostics[0].kind, DiagnosticKind::Syntax);
}

#[test]
fn leia_rejects_character_before_requesting_input() {
    let mut io = TestIo::default();

    let diagnostics = execute(&source("caracter c;\nleia(c);"), &mut io).unwrap_err();

    assert_eq!(diagnostics[0].kind, DiagnosticKind::Type);
    assert_eq!(io.input_requests, 0);
}

#[test]
fn leia_still_reads_scalar_values_from_a_line() {
    let mut io = TestIo {
        inputs: ["42".to_owned()].into(),
        ..TestIo::default()
    };

    execute(&source("inteiro n;\nleia(n);\nescreval(n);"), &mut io).unwrap();

    assert_eq!(io.output, "42\n");
    assert_eq!(io.input_types, [DataType::Integer]);
}

#[test]
fn leia_caracter_rejects_non_character_target_before_requesting_input() {
    let mut io = TestIo::default();

    let diagnostics = execute(&source("inteiro n;\nleiaCaracter(n);"), &mut io).unwrap_err();

    assert_eq!(diagnostics[0].kind, DiagnosticKind::Type);
    assert_eq!(io.input_requests, 0);
}

#[test]
fn leia_caracter_rejects_character_array_as_a_whole() {
    let mut io = TestIo::default();

    let diagnostics = execute(
        &source("caracter letras[2];\nleiaCaracter(letras);"),
        &mut io,
    )
    .unwrap_err();

    assert_eq!(diagnostics[0].kind, DiagnosticKind::Type);
    assert_eq!(io.input_requests, 0);
}

#[test]
fn stop_inside_nested_loop_ends_the_entire_program() {
    let program = source(
        "enquanto verdadeiro faca\nse verdadeiro entao\nescreva(\"x\");\nfimSe\nfimEnquanto\nescreva(\"depois\");",
    );
    let mut io = TestIo {
        stop_at_line: Some(5),
        ..TestIo::default()
    };

    execute_with_options(
        &program,
        &mut io,
        ExecutionOptions {
            max_steps: 20,
            ..ExecutionOptions::default()
        },
    )
    .unwrap();

    assert!(io.output.is_empty());
}

#[test]
fn stop_during_loop_tick_ends_the_entire_program() {
    let mut io = TestIo {
        stop_on_poll: Some(2),
        ..TestIo::default()
    };

    execute(
        &source("enquanto verdadeiro faca\nescreva(\"x\");\nfimEnquanto\nescreva(\"depois\");"),
        &mut io,
    )
    .unwrap();

    assert!(io.output.is_empty());
}

#[test]
fn stop_inside_do_while_and_for_bodies_propagates() {
    let programs = [
        source("faca\nescreva(\"x\");\nenquanto verdadeiro;\nescreva(\"depois\");"),
        source(
            "inteiro i;\npara i de 1 ate 2 passo 1 faca\nescreva(\"x\");\nfimPara\nescreva(\"depois\");",
        ),
    ];

    for program in programs {
        let stop_line = program
            .lines()
            .position(|line| line.contains("escreva(\"x\")"))
            .unwrap()
            + 1;
        let mut io = TestIo {
            stop_at_line: Some(stop_line),
            ..TestIo::default()
        };

        execute_with_options(
            &program,
            &mut io,
            ExecutionOptions {
                max_steps: 20,
                ..ExecutionOptions::default()
            },
        )
        .unwrap();

        assert!(io.output.is_empty());
    }
}

#[test]
fn do_while_body_can_contain_a_pretest_while_loop() {
    let program = source(
        "inteiro i;\nfaca\ni = 0;\nenquanto i < 2 faca\ni = i + 1;\nescreval(i);\nfimEnquanto\nenquanto falso;",
    );
    let mut io = TestIo::default();

    execute(&program, &mut io).unwrap();

    assert_eq!(io.output, "1\n2\n");
}

#[test]
fn do_while_lookahead_preserves_expression_depth_diagnostics() {
    let condition = format!("{}verdadeiro{}", "(".repeat(128), ")".repeat(128));
    let program = source(&format!(
        "faca\nenquanto {condition} faca\nfimEnquanto\nenquanto falso;"
    ));

    let diagnostics = parse(&program).unwrap_err();

    assert_eq!(
        diagnostics[0].message,
        "expressão excede o limite de profundidade"
    );
}

#[test]
fn stop_inside_routine_body_ends_the_calling_program() {
    let program = "algoritmo teste;\nprocedimento escrever()\nescreva(\"x\");\nfimProcedimento\nprincipal\nescrever();\nescreva(\"depois\");\nfimPrincipal\n";
    let mut io = TestIo {
        stop_at_line: Some(3),
        ..TestIo::default()
    };

    execute(program, &mut io).unwrap();

    assert!(io.output.is_empty());
}

#[test]
fn procedure_call_is_rejected_in_value_expression() {
    let program = "algoritmo teste;\nprocedimento executar()\nescreval(\"feito\");\nfimProcedimento\nprincipal\nescreval(executar());\nfimPrincipal\n";
    let mut io = TestIo::default();

    let diagnostics = execute(program, &mut io).unwrap_err();

    assert_eq!(diagnostics[0].kind, DiagnosticKind::Type);
    assert!(io.output.is_empty());
}

#[test]
fn duplicate_parameter_names_are_rejected_at_the_second_name() {
    let program = "algoritmo teste;\nfuncao inteiro somar(inteiro x, inteiro x)\nretorna x;\nfimFuncao\nprincipal\nfimPrincipal\n";

    let diagnostics = parse(program).unwrap_err();

    assert_eq!(diagnostics[0].kind, DiagnosticKind::Syntax);
    assert_eq!((diagnostics[0].line, diagnostics[0].column), (2, 41));
}

#[test]
fn non_finite_real_literal_is_rejected() {
    let diagnostics = parse(&source("escreval(1e999);")).unwrap_err();

    assert_eq!(diagnostics[0].kind, DiagnosticKind::Syntax);
}

#[test]
fn logical_operators_short_circuit() {
    let mut io = TestIo::default();

    execute(
        &source("escreval(falso e (1 / 0 = 0));\nescreval(verdadeiro ou (1 / 0 = 0));"),
        &mut io,
    )
    .unwrap();

    assert_eq!(io.output, "falso\nverdadeiro\n");
}

#[test]
fn typed_function_call_returns_a_value() {
    let program = "algoritmo teste;\nfuncao inteiro duplicar(inteiro n)\nretorna n * 2;\nfimFuncao\nprincipal\nescreval(duplicar(21));\nfimPrincipal\n";
    let mut io = TestIo::default();

    execute(program, &mut io).unwrap();

    assert_eq!(io.output, "42\n");
}

#[test]
fn routine_reference_is_reused_across_repeated_calls() {
    let program = "algoritmo teste;\nprocedimento incrementar(ref inteiro total)\ntotal = total + 1;\nfimProcedimento\nprincipal\ninteiro i, total;\ni = 0;\ntotal = 0;\nenquanto i < 25 faca\nincrementar(total);\ni = i + 1;\nfimEnquanto\nescreval(total);\nfimPrincipal\n";
    let mut io = TestIo::default();

    execute(program, &mut io).unwrap();

    assert_eq!(io.output, "25\n");
}

#[test]
fn arrays_can_be_declared_indexed_and_read() {
    let mut io = TestIo::default();

    execute(
        &source(
            "inteiro valores[2];\nvalores[0] = 3;\nvalores[1] = 4;\nescreval(valores[0] + valores[1]);",
        ),
        &mut io,
    )
    .unwrap();

    assert_eq!(io.output, "7\n");
}

#[test]
fn choose_runs_the_matching_case() {
    let mut io = TestIo::default();

    execute(
        &source(
            "escolha 2\ncaso 2\nescreval(\"correto\");\noutroCaso\nescreval(\"errado\");\nfimEscolha",
        ),
        &mut io,
    )
    .unwrap();

    assert_eq!(io.output, "correto\n");
}

#[test]
fn character_read_prompt_uses_character_data_type() {
    let mut io = TestIo {
        inputs: ["a".to_owned()].into(),
        ..TestIo::default()
    };

    execute(&source("caracter c;\nleiaCaracter(c);"), &mut io).unwrap();

    assert_eq!(io.input_requests, 1);
    assert_eq!(io.input_types, [DataType::Character]);
}

#[test]
fn routine_cannot_read_caller_locals() {
    let source = "algoritmo teste;\nprocedimento b()\nescreval(x);\nfimProcedimento\nprocedimento a()\ninteiro x;\nx = 42;\nb();\nfimProcedimento\nprincipal\na();\nfimPrincipal";
    assert!(execute(source, &mut TestIo::default()).is_err());
}

#[test]
fn equality_rejects_incompatible_operands() {
    for expression in ["1 == verdadeiro", "1 != verdadeiro"] {
        let diagnostics = execute(
            &source(&format!("escreval({expression});")),
            &mut TestIo::default(),
        )
        .unwrap_err();
        assert_eq!(diagnostics[0].kind, DiagnosticKind::Type);
    }
    let mut io = TestIo::default();
    execute(&source("escreval(1 == 1.0);"), &mut io).unwrap();
    assert_eq!(io.output, "verdadeiro\n");
}

#[test]
fn supplementary_characters_cannot_be_silently_truncated() {
    let mut io = TestIo::default();
    io.inputs.push_back("😀".into());
    let diagnostics = execute(
        &source("caracter c; leiaCaracter(c); escreval(c);"),
        &mut io,
    )
    .unwrap_err();
    assert!(diagnostics[0].message.contains("UTF-16"));
    assert!(io.output.is_empty());
    assert!(
        execute(
            &source("escreval(caracterTexto(\"😀\", 0));"),
            &mut TestIo::default()
        )
        .is_err()
    );
}

#[test]
fn output_limit_is_checked_before_emitting_the_statement() {
    let options = ExecutionOptions {
        max_output_bytes: 4,
        ..ExecutionOptions::default()
    };
    let mut io = TestIo::default();
    let diagnostics =
        execute_with_options(&source("escreval(\"abc\", \"def\");"), &mut io, options).unwrap_err();
    assert!(diagnostics[0].message.contains("limite de saída"));
    assert!(io.output.is_empty());
}

#[test]
fn limits_apply_to_parameters_and_converted_arrays() {
    let options = ExecutionOptions {
        max_variable_slots: 0,
        ..ExecutionOptions::default()
    };
    let program = "algoritmo teste; procedimento f(inteiro x) escreval(x); fimProcedimento principal f(7); fimPrincipal";
    let diagnostics = execute_with_options(program, &mut TestIo::default(), options).unwrap_err();
    assert!(diagnostics[0].message.contains("limite de variáveis"));

    let options = ExecutionOptions {
        max_array_length: 1,
        ..ExecutionOptions::default()
    };
    let diagnostics = execute_with_options(
        &source("escreval(tamanhoTexto(convCaractTexto(convTextoCaract(\"abc\"))));"),
        &mut TestIo::default(),
        options,
    )
    .unwrap_err();
    assert!(
        diagnostics[0]
            .message
            .contains("limite de tamanho de vetor")
    );
}
