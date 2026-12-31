use super::*;

impl<'a> Interpreter<'a> {
    pub(super) fn block(&mut self, statements: &[Statement]) -> Result<Flow, Diagnostic> {
        for statement in statements {
            if self.before_statement(statement)? {
                return Ok(Flow::Stop);
            }
            let flow = self.statement(statement)?;
            if !matches!(flow, Flow::Continue) {
                return Ok(flow);
            }
        }
        Ok(Flow::Continue)
    }

    pub(super) fn before_statement(&mut self, statement: &Statement) -> Result<bool, Diagnostic> {
        self.steps += 1;
        if self.steps > self.options.max_steps {
            return Err(self.runtime_error("limite de instruções excedido", statement));
        }
        if self.io.should_stop() {
            self.stopped = true;
            return Ok(true);
        }
        self.debug_statement(statement)
    }

    pub(super) fn debug_statement(&mut self, statement: &Statement) -> Result<bool, Diagnostic> {
        if self.io.is_debugging() || self.stepping {
            let pause_reason = Some(if self.stepping {
                PauseReason::Step
            } else {
                PauseReason::Debugger
            });
            let action = self
                .io
                .on_execution_event(&ExecutionEvent {
                    location: SourceLocation {
                        line: statement.line,
                        column: statement.column,
                    },
                    variables: self.visible_variables(),
                    pause_reason,
                })
                .map_err(|message| self.runtime_error(message, statement))?;
            match action {
                ControlAction::Continue => self.stepping = false,
                ControlAction::Step => self.stepping = true,
                ControlAction::Stop => {
                    self.stopped = true;
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }

    pub(super) fn visible_variables(&self) -> Vec<VariableSnapshot> {
        let mut visible = BTreeMap::new();
        // Lookup sees only the global scope and the current call.
        for scope in self
            .scopes
            .first()
            .into_iter()
            .chain(self.scopes.last().filter(|_| self.scopes.len() > 1))
        {
            for (name, binding) in scope {
                visible.insert(name.clone(), binding.cell.borrow().display());
            }
        }
        visible
            .into_iter()
            .map(|(name, value)| VariableSnapshot { name, value })
            .collect()
    }

    pub(super) fn statement(&mut self, statement: &Statement) -> Result<Flow, Diagnostic> {
        match &statement.kind {
            StatementKind::Declare(declarations) => {
                for declaration in declarations {
                    self.declare(declaration)?;
                }
            }
            StatementKind::Assign { target, value } => {
                let value = self.expression(value)?;
                self.assign(target, value, statement)?;
            }
            StatementKind::Write { newline, values } => {
                let mut output = String::new();
                for expression in values {
                    let value = self.expression(expression)?;
                    if matches!(&value, Value::Array { .. }) {
                        return Err(
                            self.type_error_at("não é possível escrever um vetor", expression)
                        );
                    }
                    if matches!(&value, Value::Character(unit) if (0xd800..=0xdfff).contains(unit))
                    {
                        return Err(self.type_error_at("caractere Unicode incompleto", expression));
                    }
                    let rendered;
                    let text = match &value {
                        Value::Text(text) => text.as_str(),
                        _ => {
                            rendered = value.display();
                            &rendered
                        }
                    };
                    let remaining = self
                        .options
                        .max_output_bytes
                        .saturating_sub(self.output_bytes);
                    if text.len() > remaining.saturating_sub(output.len()) {
                        return Err(self.runtime_error("limite de saída excedido", statement));
                    }
                    output.push_str(text);
                }
                if *newline {
                    if output.len()
                        >= self
                            .options
                            .max_output_bytes
                            .saturating_sub(self.output_bytes)
                    {
                        return Err(self.runtime_error("limite de saída excedido", statement));
                    }
                    output.push('\n');
                }
                self.write(&output, statement)?;
            }
            StatementKind::Read {
                targets,
                character_only,
            } => {
                for target in targets {
                    let cell = self.lvalue(target, statement)?;
                    let ty = self.binding_type(target, statement)?;
                    if *character_only && ty != Type::Character {
                        return Err(self
                            .type_error_at("'leiaCaracter' exige uma variável caracter", target));
                    }
                    if !character_only && ty.scalar() == &Type::Character {
                        return Err(self.type_error_at(
                            "'leia' não aceita variáveis caracter; use 'leiaCaracter'",
                            target,
                        ));
                    }
                    let data_type = if *character_only {
                        DataType::Character
                    } else {
                        data_type(&ty)
                    };
                    let variable_name = match &target.kind {
                        ExpressionKind::Variable(name) => Some(name.clone()),
                        _ => None,
                    };
                    let input = self
                        .io
                        .read_line_with_timeout(
                            &InputPrompt {
                                variable_name,
                                data_type,
                            },
                            Duration::from_millis(self.options.max_input_wait_millis),
                        )
                        .map_err(|message| self.runtime_error(message, statement))?;
                    let input = parse_input(&input, data_type, *character_only)
                        .map_err(|message| self.runtime_error(message, statement))?;
                    if matches!(&input, Value::Real(value) if !value.is_finite()) {
                        return Err(self.runtime_error("número real inválido", statement));
                    }
                    if matches!(&input, Value::Text(text) if text.len() > self.options.max_string_bytes)
                    {
                        return Err(
                            self.runtime_error("limite de tamanho de texto excedido", statement)
                        );
                    }
                    let ty = self.binding_type(target, statement)?;
                    *cell.borrow_mut() = coerce(input, &ty).ok_or_else(|| {
                        self.type_error("valor incompatível com a variável", statement)
                    })?;
                }
            }
            StatementKind::If { .. }
            | StatementKind::While { .. }
            | StatementKind::DoWhile { .. }
            | StatementKind::For { .. }
            | StatementKind::Choose { .. } => return self.execute_control_statement(statement),
            StatementKind::Call { name, arguments } => {
                let _ = self.call(name, arguments, statement)?;
            }
            StatementKind::Return(_) | StatementKind::Break => {
                return self.execute_control_statement(statement);
            }
            StatementKind::ClearScreen => self.io.clear_screen(),
        }
        Ok(Flow::Continue)
    }
    fn execute_control_statement(&mut self, statement: &Statement) -> Result<Flow, Diagnostic> {
        match &statement.kind {
            StatementKind::If {
                branches,
                otherwise,
            } => {
                for (condition, body) in branches {
                    let condition_value = self.expression(condition)?;
                    if self.logical(condition_value, condition)? {
                        return self.block(body);
                    }
                }
                return self.block(otherwise);
            }
            StatementKind::While { condition, body } => {
                self.loop_depth += 1;
                while {
                    let condition_value = self.expression(condition)?;
                    self.logical(condition_value, condition)?
                } {
                    if self.loop_tick(statement)? {
                        self.loop_depth -= 1;
                        return Ok(Flow::Stop);
                    }
                    match self.block(body)? {
                        Flow::Continue => {}
                        Flow::Break => break,
                        Flow::Stop => {
                            self.loop_depth -= 1;
                            return Ok(Flow::Stop);
                        }
                        returned @ Flow::Return(_) => {
                            self.loop_depth -= 1;
                            return Ok(returned);
                        }
                    }
                    if self.io.should_stop() {
                        self.stopped = true;
                        break;
                    }
                    if self.debug_statement(statement)? {
                        self.loop_depth -= 1;
                        return Ok(Flow::Stop);
                    }
                }
                self.loop_depth -= 1;
                if self.stopped {
                    return Ok(Flow::Stop);
                }
            }
            StatementKind::DoWhile { body, condition } => {
                self.loop_depth += 1;
                let mut revisiting = false;
                loop {
                    if self.loop_tick(statement)? {
                        self.loop_depth -= 1;
                        return Ok(Flow::Stop);
                    }
                    if revisiting && self.debug_statement(statement)? {
                        self.loop_depth -= 1;
                        return Ok(Flow::Stop);
                    }
                    revisiting = true;
                    match self.block(body)? {
                        Flow::Continue => {}
                        Flow::Break => break,
                        Flow::Stop => {
                            self.loop_depth -= 1;
                            return Ok(Flow::Stop);
                        }
                        returned @ Flow::Return(_) => {
                            self.loop_depth -= 1;
                            return Ok(returned);
                        }
                    }
                    let condition_value = self.expression(condition)?;
                    if self.stopped || !self.logical(condition_value, condition)? {
                        break;
                    }
                }
                self.loop_depth -= 1;
                if self.stopped {
                    return Ok(Flow::Stop);
                }
            }
            StatementKind::For {
                variable,
                start,
                end,
                step,
                body,
            } => {
                let start_value = self.expression(start)?;
                let start = self.integer(start_value, start)?;
                let end_value = self.expression(end)?;
                let end = self.integer(end_value, end)?;
                let step_value = self.expression(step)?;
                let step = self.integer(step_value, step)?;
                if step == 0 {
                    return Err(self.runtime_error("o passo do laço não pode ser zero", statement));
                }
                let binding = self.lookup(variable).ok_or_else(|| {
                    self.runtime_error(format!("variável '{variable}' não declarada"), statement)
                })?;
                if binding.ty != Type::Integer {
                    return Err(self.type_error("a variável de 'para' deve ser inteira", statement));
                }
                let cell = binding.cell.clone();
                *cell.borrow_mut() = Value::Integer(start);
                self.loop_depth += 1;
                let mut current = start;
                let mut revisiting = false;
                while if step > 0 {
                    current <= end
                } else {
                    current >= end
                } {
                    if self.loop_tick(statement)? {
                        self.loop_depth -= 1;
                        return Ok(Flow::Stop);
                    }
                    *cell.borrow_mut() = Value::Integer(current);
                    if revisiting && self.debug_statement(statement)? {
                        self.loop_depth -= 1;
                        return Ok(Flow::Stop);
                    }
                    revisiting = true;
                    match self.block(body)? {
                        Flow::Continue => {}
                        Flow::Break => break,
                        Flow::Stop => {
                            self.loop_depth -= 1;
                            return Ok(Flow::Stop);
                        }
                        returned @ Flow::Return(_) => {
                            self.loop_depth -= 1;
                            return Ok(returned);
                        }
                    }
                    if self.stopped {
                        break;
                    }
                    let Value::Integer(value) = *cell.borrow() else {
                        self.loop_depth -= 1;
                        return Err(
                            self.type_error("a variável de 'para' deve ser inteira", statement)
                        );
                    };
                    let Some(next) = value.checked_add(step) else {
                        break;
                    };
                    if (step > 0 && next > end) || (step < 0 && next < end) {
                        break;
                    }
                    current = next;
                }
                self.loop_depth -= 1;
                if self.stopped {
                    return Ok(Flow::Stop);
                }
            }
            StatementKind::Choose {
                value,
                cases,
                otherwise,
            } => {
                let value = self.expression(value)?;
                for (candidate, body) in cases {
                    if value.same(&self.expression(candidate)?) {
                        return self.block(body);
                    }
                }
                return self.block(otherwise);
            }
            StatementKind::Return(value) => {
                return Ok(Flow::Return(
                    value
                        .as_ref()
                        .map(|value| self.expression(value))
                        .transpose()?,
                ));
            }
            StatementKind::Break => {
                if self.loop_depth == 0 {
                    return Err(
                        self.runtime_error("'interrompa' só pode ser usado em um laço", statement)
                    );
                }
                return Ok(Flow::Break);
            }
            _ => unreachable!("statement dispatched to the wrong control-flow handler"),
        }
        Ok(Flow::Continue)
    }
}
