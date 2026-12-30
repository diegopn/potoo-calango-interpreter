use potoo_calango_interpreter::{ControlAction, ExecutionEvent, InputPrompt, RuntimeIo, execute};
#[derive(Default)]
struct Host {
    output: String,
    seen: Option<String>,
}
impl RuntimeIo for Host {
    fn write(&mut self, text: &str) {
        self.output.push_str(text);
    }
    fn read_line(&mut self, _: &InputPrompt) -> Result<String, String> {
        Err("unexpected input".into())
    }
    fn is_debugging(&self) -> bool {
        true
    }
    fn on_execution_event(&mut self, event: &ExecutionEvent) -> Result<ControlAction, String> {
        if event.location.line == 3 {
            self.seen = event
                .variables
                .iter()
                .find(|v| v.name == "x")
                .map(|v| v.value.clone());
        }
        Ok(ControlAction::Continue)
    }
}
#[test]
fn debugger_uses_current_and_global_scopes() {
    let source = "algoritmo teste;\nprocedimento interno()\nescreval(x);\nfimProcedimento\nprocedimento externo()\ninteiro x;\nx = 42;\ninterno();\nfimProcedimento\nprincipal\ninteiro x;\nx = 7;\nexterno();\nfimPrincipal";
    let mut host = Host::default();
    execute(source, &mut host).unwrap();
    assert_eq!(host.output, "7\n");
    assert_eq!(host.seen.as_deref(), Some("7"));
}
