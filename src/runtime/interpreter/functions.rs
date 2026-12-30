use super::*;

impl<'a> Interpreter<'a> {
    pub(super) fn call(
        &mut self,
        name: &str,
        arguments: &[Expression],
        at: &impl Location,
    ) -> Result<Value, Diagnostic> {
        if let Some(routine) = self.routines.get(name).copied() {
            return self.call_routine(routine, arguments, at);
        }
        let values = arguments
            .iter()
            .map(|argument| self.expression(argument))
            .collect::<Result<Vec<_>, _>>()?;
        self.builtin(name, values, at)
    }

    pub(super) fn call_routine(
        &mut self,
        routine: &Routine,
        arguments: &[Expression],
        at: &impl Location,
    ) -> Result<Value, Diagnostic> {
        if arguments.len() != routine.parameters.len() {
            return Err(self.error_at(
                format!(
                    "'{}' espera {} argumento(s)",
                    routine.name,
                    routine.parameters.len()
                ),
                at,
            ));
        }
        if self.calls >= self.options.max_call_depth {
            return Err(self.error_at("limite de chamadas recursivas excedido", at));
        }
        let used_slots = self.scopes.iter().map(HashMap::len).sum::<usize>();
        if routine.parameters.len() > self.options.max_variable_slots.saturating_sub(used_slots) {
            return Err(self.error_at("limite de variáveis excedido", at));
        }
        let mut scope = HashMap::with_capacity(routine.parameters.len());
        for (parameter, argument) in routine.parameters.iter().zip(arguments) {
            let binding = if parameter.by_reference {
                let cell = self.lvalue(
                    argument,
                    &Statement {
                        kind: StatementKind::Break,
                        line: at.line(),
                        column: at.column(),
                    },
                )?;
                let actual = self.binding_type(
                    argument,
                    &Statement {
                        kind: StatementKind::Break,
                        line: at.line(),
                        column: at.column(),
                    },
                )?;
                if !reference_compatible(&actual, &parameter.ty) {
                    return Err(self.error_at(
                        format!("tipo incompatível para o parâmetro '{}'", parameter.name),
                        at,
                    ));
                }
                Binding {
                    ty: parameter.ty.clone(),
                    cell,
                }
            } else {
                let value = self.expression(argument)?;
                let value = coerce(value, &parameter.ty).ok_or_else(|| {
                    self.error_at(
                        format!("tipo incompatível para o parâmetro '{}'", parameter.name),
                        at,
                    )
                })?;
                Binding {
                    ty: parameter.ty.clone(),
                    cell: Rc::new(RefCell::new(value)),
                }
            };
            scope.insert(parameter.name.clone(), binding);
        }
        self.calls += 1;
        let caller_loop_depth = self.loop_depth;
        self.loop_depth = 0;
        self.scopes.push(scope);
        let flow = self.block(&routine.body);
        self.scopes.pop();
        self.loop_depth = caller_loop_depth;
        self.calls -= 1;
        match flow? {
            Flow::Return(Some(value)) => {
                let Some(return_type) = &routine.return_type else {
                    return Err(self.error_at("procedimento não pode retornar valor", at));
                };
                coerce(value, return_type)
                    .ok_or_else(|| self.error_at("tipo de retorno incompatível", at))
            }
            Flow::Return(None) if routine.return_type.is_some() => {
                Err(self.error_at("função precisa retornar um valor", at))
            }
            Flow::Return(None) | Flow::Continue if routine.return_type.is_none() => Ok(Value::Unit),
            Flow::Return(None) => Err(self.error_at("função precisa retornar um valor", at)),
            Flow::Continue => Err(self.error_at("função terminou sem retornar um valor", at)),
            Flow::Break => Err(self.error_at("'interrompa' sem laço", at)),
            Flow::Stop => Err(self.error_at("execução interrompida", at)),
        }
    }
}

fn reference_compatible(actual: &Type, expected: &Type) -> bool {
    match (actual, expected) {
        (Type::Array(actual, actual_dimensions), Type::Array(expected, expected_dimensions)) => {
            reference_compatible(actual, expected)
                && actual_dimensions.len() == expected_dimensions.len()
                && actual_dimensions
                    .iter()
                    .zip(expected_dimensions)
                    .all(|(actual, expected)| {
                        expected.is_none_or(|expected| *actual == Some(expected))
                    })
        }
        _ => actual == expected,
    }
}
