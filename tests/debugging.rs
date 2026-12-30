use std::collections::VecDeque;

use potoo_calango_interpreter::{
    ControlAction, ExecutionEvent, ExecutionOptions, InputPrompt, PauseReason, RuntimeIo, execute,
    execute_with_options,
};

#[derive(Default)]
struct Host {
    output: String,
    events: Vec<ExecutionEvent>,
    actions: VecDeque<ControlAction>,
    debugging: bool,
    polls: usize,
    stop_at_poll: Option<usize>,
}

impl RuntimeIo for Host {
    fn write(&mut self, text: &str) {
        self.output.push_str(text);
    }

    fn read_line(&mut self, _: &InputPrompt) -> Result<String, String> {
        Err("unexpected input".into())
    }

    fn should_stop(&mut self) -> bool {
        self.polls += 1;
        self.stop_at_poll == Some(self.polls)
    }

    fn is_debugging(&self) -> bool {
        self.debugging
    }

    fn on_execution_event(&mut self, event: &ExecutionEvent) -> Result<ControlAction, String> {
        self.events.push(event.clone());
        Ok(self.actions.pop_front().unwrap_or(ControlAction::Step))
    }
}

#[test]
fn empty_loop_can_be_stepped_and_stopped_without_output() {
    for body in [
        "enquanto verdadeiro faca\nfimEnquanto",
        "faca\nenquanto verdadeiro;",
        "inteiro i;\npara i de 1 ate 100 passo 1 faca\nfimPara",
    ] {
        let source =
            format!("algoritmo teste;\nprincipal\n{body}\nescreval(\"depois\");\nfimPrincipal");
        let mut host = Host {
            debugging: true,
            actions: [
                ControlAction::Step,
                ControlAction::Step,
                ControlAction::Stop,
            ]
            .into(),
            ..Host::default()
        };
        execute_with_options(
            &source,
            &mut host,
            ExecutionOptions {
                max_steps: 30,
                ..ExecutionOptions::default()
            },
        )
        .unwrap();
        assert!(host.output.is_empty(), "{body}");
        assert_eq!(host.events.len(), 3, "{body}");
        assert_eq!(host.events[2].pause_reason, Some(PauseReason::Step));
    }
}

#[test]
fn cancellation_is_polled_in_empty_loops_without_debugging() {
    let source = "algoritmo teste;\nprincipal\nenquanto verdadeiro faca\nfimEnquanto\nescreval(1);\nfimPrincipal";
    let mut host = Host {
        stop_at_poll: Some(8),
        ..Host::default()
    };
    execute(source, &mut host).unwrap();
    assert_eq!(host.polls, 8);
    assert!(host.output.is_empty());
    assert!(host.events.is_empty());
}

#[test]
fn nested_calls_restore_shadowed_values_and_match_normal_output() {
    let source = "algoritmo teste;\nprocedimento interno(ref inteiro x)\n inteiro local;\n local = 3;\n x = x + local;\nfimProcedimento\nprocedimento externo(inteiro x)\n inteiro local;\n local = 2;\n interno(x);\n escreval(x, local);\nfimProcedimento\nprincipal\n inteiro x;\n x = 1;\n externo(x);\n escreval(x);\nfimPrincipal";
    let mut normal = Host::default();
    execute(source, &mut normal).unwrap();
    let mut debug = Host {
        debugging: true,
        ..Host::default()
    };
    execute(source, &mut debug).unwrap();
    assert_eq!(normal.output, "42\n1\n");
    assert_eq!(debug.output, normal.output);
    let value_at = |line, name: &str| {
        debug
            .events
            .iter()
            .find(|event| event.location.line == line)
            .unwrap()
            .variables
            .iter()
            .find(|variable| variable.name == name)
            .unwrap()
            .value
            .as_str()
    };
    assert_eq!(value_at(5, "x"), "1");
    assert_eq!(value_at(5, "local"), "3");
    assert_eq!(value_at(11, "x"), "4");
    assert_eq!(value_at(11, "local"), "2");
    assert_eq!(value_at(17, "x"), "1");
    assert!(
        !debug
            .events
            .iter()
            .find(|event| event.location.line == 17)
            .unwrap()
            .variables
            .iter()
            .any(|variable| variable.name == "local")
    );
    let inner_event = debug
        .events
        .iter()
        .position(|event| event.location.line == 5)
        .unwrap();
    let mut stopped = Host {
        debugging: true,
        actions: std::iter::repeat_n(ControlAction::Step, inner_event)
            .chain([ControlAction::Stop])
            .collect(),
        ..Host::default()
    };
    execute(source, &mut stopped).unwrap();
    assert!(stopped.output.is_empty());
    assert_eq!(stopped.events.last().unwrap().location.line, 5);
}
