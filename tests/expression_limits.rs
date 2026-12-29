use potoo_calango_interpreter::{InputPrompt, RuntimeIo, execute, parse};
use std::process::Command;

#[test]
fn long_expressions_are_rejected_without_aborting_the_host() {
    const CHILD: &str = "POTOO_EXPRESSION_LIMIT_TEST_CHILD";
    if std::env::var_os(CHILD).is_none() {
        let status = Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "long_expressions_are_rejected_without_aborting_the_host",
            ])
            .env(CHILD, "1")
            .status()
            .unwrap();
        assert!(status.success(), "parsing terminated the host process");
        return;
    }
    std::thread::Builder::new()
        .stack_size(128 * 1024)
        .spawn(|| {
            let sum = vec!["1"; 10_000].join("+");
            let indexes = "[0]".repeat(3_000);
            for statement in [
                format!("escreval({sum});"),
                format!("escreval(a{indexes});"),
                format!("a{indexes}=1;"),
                format!("leia(a{indexes});"),
                format!("a{indexes}="),
            ] {
                let source = format!("algoritmo teste; principal {statement} fimPrincipal");
                let diagnostics = parse(&source).unwrap_err();
                assert!(diagnostics[0].message.contains("limite"));
            }
            let sum = vec!["1"; 64].join("+");
            let source = format!("algoritmo teste; principal escreval({sum}); fimPrincipal");
            struct Output(String);
            impl RuntimeIo for Output {
                fn write(&mut self, text: &str) {
                    self.0.push_str(text);
                }

                fn read_line(&mut self, _: &InputPrompt) -> Result<String, String> {
                    Err("entrada inesperada".into())
                }
            }
            let mut output = Output(String::new());
            execute(&source, &mut output).unwrap();
            assert_eq!(output.0, "64\n");
            let indexes = "[0]".repeat(63);
            let source = format!(
                "algoritmo teste; principal inteiro a[1]; escreval(a{indexes}); fimPrincipal"
            );
            let diagnostics = execute(&source, &mut output).unwrap_err();
            assert!(diagnostics[0].message.contains("indexação"));
            let source =
                format!("algoritmo teste; principal inteiro a[1]; a{indexes}=1; fimPrincipal");
            let diagnostics = execute(&source, &mut output).unwrap_err();
            assert!(diagnostics[0].message.contains("indexação"));
        })
        .unwrap()
        .join()
        .unwrap();
}
