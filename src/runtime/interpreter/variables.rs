use super::*;

impl<'a> Interpreter<'a> {
    pub(super) fn declare(&mut self, declaration: &VariableDeclaration) -> Result<(), Diagnostic> {
        if self.scopes.iter().map(HashMap::len).sum::<usize>() >= self.options.max_variable_slots {
            return Err(Diagnostic::new(
                DiagnosticKind::Runtime,
                "limite de variáveis excedido",
                declaration.line,
                declaration.column,
            ));
        }
        if self
            .scopes
            .last()
            .is_some_and(|scope| scope.contains_key(&declaration.name))
        {
            return Err(Diagnostic::new(
                DiagnosticKind::Syntax,
                format!("a variável '{}' já foi declarada", declaration.name),
                declaration.line,
                declaration.column,
            ));
        }
        let value = default_value(&declaration.ty, self.options.max_array_length)
            .map_err(|message| self.error(message, declaration.line, declaration.column))?;
        let scope = self.scopes.last_mut().expect("there is always a scope");
        scope.insert(
            declaration.name.clone(),
            Binding {
                ty: declaration.ty.clone(),
                cell: Rc::new(RefCell::new(value)),
            },
        );
        Ok(())
    }

    pub(super) fn assign(
        &mut self,
        target: &Expression,
        value: Value,
        statement: &Statement,
    ) -> Result<(), Diagnostic> {
        let ty = self.binding_type(target, statement)?;
        let value = coerce(value, &ty)
            .ok_or_else(|| self.type_error("valor incompatível com a variável", statement))?;
        *self.lvalue(target, statement)?.borrow_mut() = value;
        Ok(())
    }

    pub(super) fn lvalue(
        &mut self,
        expression: &Expression,
        statement: &Statement,
    ) -> Result<Cell, Diagnostic> {
        match &expression.kind {
            ExpressionKind::Variable(name) => self
                .lookup(name)
                .map(|binding| binding.cell.clone())
                .ok_or_else(|| {
                    self.runtime_error(format!("variável '{name}' não declarada"), statement)
                }),
            ExpressionKind::Index(array, index) => {
                let array = self.expression(array)?;
                let Value::Array { values, .. } = array else {
                    return Err(self.type_error("indexação exige um vetor ou matriz", statement));
                };
                let index_value = self.expression(index)?;
                let index = usize::try_from(self.integer(index_value, expression)?)
                    .map_err(|_| self.runtime_error("índice fora dos limites", statement))?;
                values.borrow().get(index).cloned().ok_or_else(|| {
                    self.runtime_error(format!("índice {index} fora dos limites"), statement)
                })
            }
            _ => Err(self.type_error("o destino precisa ser uma variável", statement)),
        }
    }

    pub(super) fn binding_type(
        &mut self,
        expression: &Expression,
        statement: &Statement,
    ) -> Result<Type, Diagnostic> {
        let mut current = expression;
        let mut indexes = 0;
        while let ExpressionKind::Index(array, _) = &current.kind {
            indexes += 1;
            current = array;
        }
        let ExpressionKind::Variable(name) = &current.kind else {
            return Err(self.type_error("o destino precisa ser uma variável", statement));
        };
        let mut ty = self
            .lookup(name)
            .map(|binding| binding.ty.clone())
            .ok_or_else(|| {
                self.runtime_error(format!("variável '{name}' não declarada"), statement)
            })?;
        for _ in 0..indexes {
            ty = ty
                .element()
                .ok_or_else(|| self.type_error("indexação exige um vetor ou matriz", statement))?;
        }
        Ok(ty)
    }
}

fn default_value(ty: &Type, max_array_length: usize) -> Result<Value, String> {
    default_value_with_count(ty, max_array_length, &mut 0)
}

fn default_value_with_count(
    ty: &Type,
    max_array_length: usize,
    array_elements: &mut usize,
) -> Result<Value, String> {
    match ty {
        Type::Integer => Ok(Value::Integer(0)),
        Type::Real => Ok(Value::Real(0.0)),
        Type::Logical => Ok(Value::Logical(false)),
        Type::Character => Ok(Value::Character(0)),
        Type::Text => Ok(Value::Text(String::new())),
        Type::Array(inner, dimensions) => {
            let length = dimensions.first().copied().flatten().unwrap_or(0);
            *array_elements = array_elements.saturating_add(length);
            if *array_elements > max_array_length {
                return Err("tamanho do vetor excede o limite".to_owned());
            }
            let child_type = if dimensions.len() > 1 {
                Type::Array(inner.clone(), dimensions[1..].to_vec())
            } else {
                (**inner).clone()
            };
            let values = (0..length)
                .map(|_| {
                    default_value_with_count(&child_type, max_array_length, array_elements)
                        .map(|value| Rc::new(RefCell::new(value)))
                })
                .collect::<Result<Vec<_>, _>>()?;
            Ok(Value::Array {
                ty: ty.clone(),
                values: Rc::new(RefCell::new(values)),
            })
        }
    }
}

pub(super) fn compatible(actual: &Type, expected: &Type) -> bool {
    match (actual, expected) {
        (Type::Array(actual, actual_dimensions), Type::Array(expected, expected_dimensions)) => {
            compatible(actual, expected)
                && actual_dimensions.len() == expected_dimensions.len()
                && actual_dimensions
                    .iter()
                    .zip(expected_dimensions)
                    .all(|(actual, expected)| {
                        expected.is_none_or(|expected| *actual == Some(expected))
                    })
        }
        (Type::Integer, Type::Real) => true,
        _ => actual == expected,
    }
}

pub(super) fn coerce(value: Value, ty: &Type) -> Option<Value> {
    match (value, ty) {
        (value @ Value::Integer(_), Type::Integer)
        | (value @ Value::Real(_), Type::Real)
        | (value @ Value::Logical(_), Type::Logical)
        | (value @ Value::Character(_), Type::Character)
        | (value @ Value::Text(_), Type::Text) => Some(value),
        (Value::Integer(value), Type::Real) => Some(Value::Real(value as f64)),
        (Value::Array { ty, values }, expected @ Type::Array(_, _)) => {
            compatible(&ty, expected).then_some(Value::Array { ty, values })
        }
        _ => None,
    }
}
