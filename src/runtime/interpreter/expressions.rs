use super::*;

impl<'a> Interpreter<'a> {
    pub(super) fn expression(&mut self, expression: &Expression) -> Result<Value, Diagnostic> {
        let value = match &expression.kind {
            ExpressionKind::Integer(value) => Value::Integer(*value),
            ExpressionKind::Real(value) => Value::Real(*value),
            ExpressionKind::Logical(value) => Value::Logical(*value),
            ExpressionKind::Character(value) => Value::Character(*value),
            ExpressionKind::Text(value) => Value::Text(value.clone()),
            ExpressionKind::Variable(name) => self
                .lookup(name)
                .map(|binding| binding.cell.borrow().clone())
                .ok_or_else(|| {
                    self.error(
                        format!("variável '{name}' não declarada"),
                        expression.line,
                        expression.column,
                    )
                })?,
            ExpressionKind::Index(array, index) => {
                let array = self.expression(array)?;
                let Value::Array { values, .. } = array else {
                    return Err(
                        self.type_error_at("indexação exige um vetor ou matriz", expression)
                    );
                };
                let index_value = self.expression(index)?;
                let index = usize::try_from(self.integer(index_value, expression)?)
                    .map_err(|_| self.runtime_error_at("índice fora dos limites", expression))?;
                values
                    .borrow()
                    .get(index)
                    .map(|value| value.borrow().clone())
                    .ok_or_else(|| {
                        self.runtime_error_at(
                            format!("índice {index} fora dos limites"),
                            expression,
                        )
                    })?
            }
            ExpressionKind::Call { name, arguments } => {
                if self
                    .routines
                    .get(name.as_str())
                    .is_some_and(|routine| routine.return_type.is_none())
                {
                    return Err(self.type_error_at(
                        format!("procedimento '{name}' não pode ser usado como valor"),
                        expression,
                    ));
                }
                self.call(name, arguments, expression)?
            }
            ExpressionKind::Unary { operator, operand } => {
                let operand = self.expression(operand)?;
                match operator.as_str() {
                    "nao" => Value::Logical(!self.logical(operand, expression)?),
                    "-" => match operand {
                        Value::Integer(value) => {
                            Value::Integer(value.checked_neg().ok_or_else(|| {
                                self.runtime_error_at("estouro em negação", expression)
                            })?)
                        }
                        Value::Real(value) => Value::Real(-value),
                        _ => return Err(self.type_error_at("negação exige um número", expression)),
                    },
                    _ => return Err(self.type_error_at("operador unário desconhecido", expression)),
                }
            }
            ExpressionKind::Binary {
                left,
                operator,
                right,
            } => {
                let left_value = self.expression(left)?;
                if matches!(
                    (operator.as_str(), &left_value),
                    ("e", Value::Logical(false))
                ) {
                    Value::Logical(false)
                } else if matches!(
                    (operator.as_str(), &left_value),
                    ("ou", Value::Logical(true))
                ) {
                    Value::Logical(true)
                } else {
                    let right_value = self.expression(right)?;
                    self.binary(left_value, operator, right_value, expression)?
                }
            }
            ExpressionKind::Formatted {
                value,
                width,
                decimals,
            } => {
                if *width > self.options.max_string_bytes
                    || decimals.is_some_and(|decimals| decimals > self.options.max_string_bytes)
                {
                    return Err(
                        self.runtime_error_at("formatação excede o limite de texto", expression)
                    );
                }
                let value = self.expression(value)?;
                let formatted = match (value, decimals) {
                    (Value::Real(value), Some(decimals)) => format!("{value:>width$.decimals$}"),
                    (Value::Real(value), None) => format!("{value:>width$.6}"),
                    (Value::Integer(value), None) => format!("{value:>width$}"),
                    (Value::Integer(_), Some(_)) => {
                        return Err(self
                            .type_error_at("formatação decimal exige um número real", expression));
                    }
                    _ => return Err(self.type_error_at("formatação exige um número", expression)),
                };
                Value::Text(formatted)
            }
        };
        if matches!(&value, Value::Text(text) if text.len() > self.options.max_string_bytes) {
            return Err(self.runtime_error_at("limite de tamanho de texto excedido", expression));
        }
        Ok(value)
    }

    pub(super) fn binary(
        &self,
        left: Value,
        operator: &str,
        right: Value,
        expression: &Expression,
    ) -> Result<Value, Diagnostic> {
        let error = || self.type_error_at("operandos incompatíveis", expression);
        match operator {
            "e" | "ou" => Ok(Value::Logical(match (operator, left, right) {
                ("e", Value::Logical(left), Value::Logical(right)) => left && right,
                ("ou", Value::Logical(left), Value::Logical(right)) => left || right,
                _ => return Err(error()),
            })),
            "=" | "==" | "!=" => {
                if matches!((&left, &right), (Value::Text(_), _) | (_, Value::Text(_))) {
                    return Err(self.type_error_at(
                        "textos devem ser comparados com 'comparaTexto'",
                        expression,
                    ));
                }
                Ok(Value::Logical(if operator == "!=" {
                    !left.same(&right)
                } else {
                    left.same(&right)
                }))
            }
            "<" | "<=" | ">" | ">=" => {
                let ordering = match (&left, &right) {
                    (Value::Integer(left), Value::Integer(right)) => left.partial_cmp(right),
                    _ if left.as_real().is_some() && right.as_real().is_some() => {
                        left.as_real().and_then(|left| {
                            right.as_real().and_then(|right| left.partial_cmp(&right))
                        })
                    }
                    (Value::Text(_), _) | (_, Value::Text(_)) => {
                        return Err(self.type_error_at(
                            "textos devem ser comparados com 'comparaTexto'",
                            expression,
                        ));
                    }
                    (Value::Character(left), Value::Character(right)) => Some(left.cmp(right)),
                    _ => return Err(error()),
                };
                let ordering = ordering.ok_or_else(|| {
                    self.runtime_error_at("não é possível comparar valores indefinidos", expression)
                })?;
                Ok(Value::Logical(match operator {
                    "<" => ordering.is_lt(),
                    "<=" => !ordering.is_gt(),
                    ">" => ordering.is_gt(),
                    _ => !ordering.is_lt(),
                }))
            }
            "+" if matches!(
                (&left, &right),
                (Value::Text(_) | Value::Character(_), _)
                    | (_, Value::Text(_) | Value::Character(_))
            ) =>
            {
                let mut text = String::new();
                left.display_into(&mut text);
                right.display_into(&mut text);
                Ok(Value::Text(text))
            }
            "+" | "-" | "*" | "/" | "\\" | "%" | "mod" => {
                let (Some(left_number), Some(right_number)) = (left.as_real(), right.as_real())
                else {
                    return Err(error());
                };
                if matches!(operator, "/" | "\\" | "%" | "mod") && right_number == 0.0 {
                    return Err(self.runtime_error_at("divisão por zero", expression));
                }
                let integer =
                    matches!(left, Value::Integer(_)) && matches!(right, Value::Integer(_));
                if integer && operator != "/" {
                    let (left, right) = (left.as_integer().unwrap(), right.as_integer().unwrap());
                    let result = match operator {
                        "+" => left.checked_add(right),
                        "-" => left.checked_sub(right),
                        "*" => left.checked_mul(right),
                        "\\" => left.checked_div(right),
                        "%" | "mod" => left.checked_rem(right),
                        _ => None,
                    }
                    .ok_or_else(|| {
                        self.runtime_error_at("estouro na operação aritmética", expression)
                    })?;
                    Ok(Value::Integer(result))
                } else {
                    let result = match operator {
                        "+" => left_number + right_number,
                        "-" => left_number - right_number,
                        "*" => left_number * right_number,
                        "/" => left_number / right_number,
                        "\\" => (left_number / right_number).trunc(),
                        "%" | "mod" => left_number % right_number,
                        _ => unreachable!(),
                    };
                    if result.is_finite() {
                        Ok(Value::Real(result))
                    } else {
                        Err(self.runtime_error_at("resultado real fora do intervalo", expression))
                    }
                }
            }
            _ => Err(self.type_error_at("operador desconhecido", expression)),
        }
    }
}
