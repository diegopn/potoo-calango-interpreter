use potoo_calango_interpreter::editor_output_line_break;

#[test]
fn output_commands_report_native_line_break_behavior() {
    assert_eq!(editor_output_line_break("escreva"), Some(false));
    assert_eq!(editor_output_line_break("escreval"), Some(true));
    assert_eq!(editor_output_line_break("unknown"), None);
}
