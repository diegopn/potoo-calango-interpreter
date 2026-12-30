use super::*;

impl<'a> Interpreter<'a> {
    pub(super) fn lookup(&self, name: &str) -> Option<Binding> {
        self.scopes
            .last()
            .and_then(|scope| scope.get(name))
            .or_else(|| self.scopes.first().and_then(|scope| scope.get(name)))
            .cloned()
    }

    pub(super) fn loop_tick(&mut self, statement: &Statement) -> Result<bool, Diagnostic> {
        self.steps += 1;
        if self.steps > self.options.max_steps {
            return Err(self.runtime_error("limite de instruções excedido", statement));
        }
        if self.io.should_stop() {
            self.stopped = true;
            return Ok(true);
        }
        Ok(false)
    }

    pub(super) fn logical(&self, value: Value, at: &impl Location) -> Result<bool, Diagnostic> {
        match value {
            Value::Logical(value) => Ok(value),
            _ => Err(self.error_at("a condição deve ser lógica", at)),
        }
    }

    pub(super) fn integer(&self, value: Value, at: &impl Location) -> Result<i64, Diagnostic> {
        value
            .as_integer()
            .ok_or_else(|| self.error_at("esperado um número inteiro", at))
    }
}
