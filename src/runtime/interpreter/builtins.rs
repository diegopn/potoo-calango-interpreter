use super::*;

impl<'a> Interpreter<'a> {
    pub(super) fn builtin(
        &mut self,
        name: &str,
        mut args: Vec<Value>,
        at: &impl Location,
    ) -> Result<Value, Diagnostic> {
        let arity = |expected: usize| {
            if args.len() == expected {
                Ok(())
            } else {
                Err(self.error_at(format!("'{name}' espera {expected} argumento(s)"), at))
            }
        };
        let numeric = |value: &Value| value.as_real();
        match name {
            "pi" => {
                arity(0)?;
                Ok(Value::Real(std::f64::consts::PI))
            }
            "abs" | "absoluto" => {
                arity(1)?;
                match args.remove(0) {
                    Value::Integer(value) => value
                        .checked_abs()
                        .map(Value::Integer)
                        .ok_or_else(|| self.error_at("resultado fora do intervalo inteiro", at)),
                    Value::Real(value) => Ok(Value::Real(value.abs())),
                    _ => Err(self.error_at("'abs' exige um número", at)),
                }
            }
            "exp" => {
                arity(2)?;
                let base =
                    numeric(&args[0]).ok_or_else(|| self.error_at("'exp' exige números", at))?;
                let exponent =
                    numeric(&args[1]).ok_or_else(|| self.error_at("'exp' exige números", at))?;
                let result = base.powf(exponent);
                if result.is_finite() {
                    Ok(Value::Real(result))
                } else {
                    Err(self.error_at("resultado real fora do intervalo", at))
                }
            }
            "raizQuadrada" => {
                arity(1)?;
                let value = numeric(&args[0])
                    .ok_or_else(|| self.error_at("a função exige um número", at))?;
                let result = value.sqrt();
                if result.is_finite() {
                    Ok(Value::Real(result))
                } else {
                    Err(self.error_at("resultado real fora do intervalo", at))
                }
            }
            "aleatorio" => {
                arity(1)?;
                let upper = args[0]
                    .as_integer()
                    .filter(|upper| *upper > 0)
                    .ok_or_else(|| self.error_at("'aleatorio' exige um inteiro positivo", at))?;
                self.random_state ^= self.random_state << 13;
                self.random_state ^= self.random_state >> 7;
                self.random_state ^= self.random_state << 17;
                Ok(Value::Integer((self.random_state % upper as u64) as i64))
            }
            "asciiCaracter" => {
                arity(1)?;
                let Value::Integer(value) = args.remove(0) else {
                    return Err(self.error_at("'asciiCaracter' exige um inteiro", at));
                };
                u8::try_from(value)
                    .ok()
                    .filter(|value| value.is_ascii())
                    .map(|value| Value::Character(u16::from(value)))
                    .ok_or_else(|| self.error_at("código ASCII inválido", at))
            }
            "caracterAscii" => {
                arity(1)?;
                match args.remove(0) {
                    Value::Character(value) if value <= 127 => Ok(Value::Integer(i64::from(value))),
                    _ => Err(self.error_at("'caracterAscii' exige um caractere ASCII", at)),
                }
            }
            "caracterTexto" => {
                arity(2)?;
                let Value::Text(text) = args.remove(0) else {
                    return Err(self.error_at("'caracterTexto' exige um texto", at));
                };
                let index = args[0]
                    .as_integer()
                    .and_then(|index| usize::try_from(index).ok())
                    .ok_or_else(|| self.error_at("índice de texto inválido", at))?;
                text.encode_utf16()
                    .nth(index)
                    .map(Value::Character)
                    .ok_or_else(|| self.error_at("índice de texto fora dos limites", at))
            }
            "convCaractTexto" => {
                arity(1)?;
                let Value::Array { ty, values } = args.remove(0) else {
                    return Err(self.error_at("'convCaractTexto' exige um vetor", at));
                };
                if ty.scalar() != &Type::Character {
                    return Err(self.error_at("'convCaractTexto' exige um vetor de caracteres", at));
                }
                let units = values
                    .borrow()
                    .iter()
                    .map(|value| match &*value.borrow() {
                        Value::Character(character) => Ok(*character),
                        _ => Err(self.error_at("vetor de caracteres inválido", at)),
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                let text = String::from_utf16(&units)
                    .map_err(|_| self.error_at("vetor contém caracteres inválidos", at))?;
                Ok(Value::Text(text))
            }
            "convTextoCaract" => {
                arity(1)?;
                match args.remove(0) {
                    Value::Text(value) => {
                        let characters = value
                            .encode_utf16()
                            .map(|character| Rc::new(RefCell::new(Value::Character(character))))
                            .collect::<Vec<_>>();
                        let length = characters.len();
                        Ok(Value::Array {
                            ty: Type::Array(Box::new(Type::Character), vec![Some(length)]),
                            values: Rc::new(RefCell::new(characters)),
                        })
                    }
                    _ => Err(self.error_at("a função exige um texto", at)),
                }
            }
            "comparaTexto" => {
                arity(2)?;
                let (Value::Text(left), Value::Text(right)) = (args.remove(0), args.remove(0))
                else {
                    return Err(self.error_at("'comparaTexto' exige dois textos", at));
                };
                Ok(Value::Integer(
                    match left.encode_utf16().cmp(right.encode_utf16()) {
                        std::cmp::Ordering::Less => -1,
                        std::cmp::Ordering::Equal => 0,
                        std::cmp::Ordering::Greater => 1,
                    },
                ))
            }
            "copia" => {
                arity(3)?;
                let (Value::Text(text), Some(start), Some(end)) =
                    (args.remove(0), args[0].as_integer(), args[1].as_integer())
                else {
                    return Err(self.error_at("'copia' espera texto e duas posições inteiras", at));
                };
                let start = usize::try_from(start)
                    .map_err(|_| self.error_at("posição inicial inválida em 'copia'", at))?;
                let end = usize::try_from(end)
                    .map_err(|_| self.error_at("posição final inválida em 'copia'", at))?;
                if start > end {
                    return Err(self.error_at("posição inicial maior que a final em 'copia'", at));
                }
                let selected_length = end
                    .checked_sub(start)
                    .and_then(|length| length.checked_add(1))
                    .ok_or_else(|| {
                        self.error_at("posição final fora dos limites em 'copia'", at)
                    })?;
                let mut units = Vec::new();
                for (index, unit) in text.encode_utf16().enumerate() {
                    if index >= start {
                        units.push(unit);
                    }
                    if index == end {
                        break;
                    }
                }
                if units.len() != selected_length {
                    return Err(self.error_at("posição final fora dos limites em 'copia'", at));
                }
                let text = String::from_utf16(&units)
                    .map_err(|_| self.error_at("'copia' divide um caractere Unicode", at))?;
                Ok(Value::Text(text))
            }
            "maiusculo" | "minusculo" => {
                arity(1)?;
                match args.remove(0) {
                    Value::Text(value) => Ok(Value::Text(if name == "maiusculo" {
                        value.to_uppercase()
                    } else {
                        value.to_lowercase()
                    })),
                    _ => Err(self.error_at("a função exige um texto", at)),
                }
            }
            "maiusculoCaracter" | "minusculoCaracter" => {
                arity(1)?;
                let uppercase = name == "maiusculoCaracter";
                match args.remove(0) {
                    Value::Character(value) => {
                        let mapped = char::from_u32(u32::from(value))
                            .and_then(|character| single_case_mapping(character, uppercase));
                        Ok(Value::Character(mapped.unwrap_or(value)))
                    }
                    _ => Err(self.error_at("a função exige um caractere", at)),
                }
            }
            "tamanhoTexto" => {
                arity(1)?;
                match args.remove(0) {
                    Value::Text(value) => Ok(Value::Integer(value.encode_utf16().count() as i64)),
                    _ => Err(self.error_at("'tamanhoTexto' exige um texto", at)),
                }
            }
            _ => Err(self.error_at(format!("função '{name}' não declarada"), at)),
        }
    }
}

fn single_case_mapping(character: char, uppercase: bool) -> Option<u16> {
    if uppercase {
        let mut mapping = character.to_uppercase();
        encode_single_case_mapping(&mut mapping)
    } else {
        let mut mapping = character.to_lowercase();
        encode_single_case_mapping(&mut mapping)
    }
}

fn encode_single_case_mapping(mapping: &mut impl Iterator<Item = char>) -> Option<u16> {
    let character = mapping.next()?;
    if mapping.next().is_some() {
        return None;
    }
    let mut utf16 = [0; 2];
    Some(character.encode_utf16(&mut utf16)[0])
}

#[cfg(test)]
mod case_mapping_tests {
    use super::single_case_mapping;

    #[test]
    fn single_character_case_changes_without_expanding() {
        assert_eq!(single_case_mapping('a', true), Some('A' as u16));
        assert_eq!(single_case_mapping('A', false), Some('a' as u16));
    }

    #[test]
    fn multi_character_case_changes_keep_the_original_character() {
        assert_eq!(single_case_mapping('ß', true), None);
        assert_eq!(single_case_mapping('İ', false), None);
    }
}
