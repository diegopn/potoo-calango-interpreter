use std::{
    fs,
    io::{self, BufRead, BufWriter, IsTerminal, Write},
    process::ExitCode,
};

use potoo_calango_interpreter::RuntimeIo;

struct ConsoleIo {
    output: BufWriter<io::Stdout>,
    output_error: Option<io::Error>,
}

impl ConsoleIo {
    fn new() -> Self {
        Self {
            output: BufWriter::new(io::stdout()),
            output_error: None,
        }
    }

    fn flush_output(&mut self) -> io::Result<()> {
        if let Some(error) = self.output_error.take() {
            return Err(error);
        }
        self.output.flush()
    }
}

impl RuntimeIo for ConsoleIo {
    fn write(&mut self, text: &str) {
        if self.output_error.is_none()
            && let Err(error) = self.output.write_all(text.as_bytes())
        {
            self.output_error = Some(error);
        }
    }

    fn clear_screen(&mut self) {
        if io::stdout().is_terminal() {
            self.write("\x1b[2J\x1b[H");
        }
    }

    fn read_line(
        &mut self,
        prompt: &potoo_calango_interpreter::InputPrompt,
    ) -> Result<String, String> {
        self.flush_output().map_err(|error| error.to_string())?;
        if let Some(name) = &prompt.variable_name {
            eprint!("{name}: ");
        }
        read_console_line()
    }
}

fn read_console_line() -> Result<String, String> {
    let mut input = String::new();
    if io::stdin()
        .lock()
        .read_line(&mut input)
        .map_err(|error| error.to_string())?
        == 0
    {
        return Err("standard input is closed".to_owned());
    }
    Ok(input.trim_end_matches(['\r', '\n']).to_owned())
}

fn main() -> ExitCode {
    let mut arguments = std::env::args_os();
    let program = arguments.next().unwrap_or_default();
    let Some(source_path) = arguments.next() else {
        eprintln!(
            "Usage: {} <source-file>",
            std::path::Path::new(&program).display()
        );
        return ExitCode::FAILURE;
    };
    if arguments.next().is_some() {
        eprintln!(
            "Usage: {} <source-file>",
            std::path::Path::new(&program).display()
        );
        return ExitCode::FAILURE;
    }

    let source = match fs::read_to_string(&source_path) {
        Ok(source) => source,
        Err(error) => {
            eprintln!(
                "cannot read {}: {error}",
                std::path::Path::new(&source_path).display()
            );
            return ExitCode::FAILURE;
        }
    };

    let mut io = ConsoleIo::new();
    let result = potoo_calango_interpreter::execute(&source, &mut io);
    if let Err(error) = io.flush_output() {
        eprintln!("cannot write standard output: {error}");
        return ExitCode::FAILURE;
    }
    match result {
        Ok(_) => ExitCode::SUCCESS,
        Err(diagnostics) => {
            for diagnostic in diagnostics {
                eprintln!("{diagnostic}");
            }
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clearing_a_redirected_output_does_not_emit_control_sequences() {
        if !io::stdout().is_terminal() {
            let mut console = ConsoleIo::new();
            let before = console.output.buffer().to_vec();
            console.clear_screen();
            assert_eq!(console.output.buffer(), before);
            console.flush_output().unwrap();
        }
    }
}
