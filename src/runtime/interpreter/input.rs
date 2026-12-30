use super::*;

impl<'a> Interpreter<'a> {
    pub(super) fn write(&mut self, text: &str, statement: &Statement) -> Result<(), Diagnostic> {
        self.output_bytes = self.output_bytes.saturating_add(text.len());
        if self.output_bytes > self.options.max_output_bytes {
            return Err(self.runtime_error("limite de saída excedido", statement));
        }
        self.io.write(text);
        Ok(())
    }
}
pub(super) fn data_type(ty: &Type) -> DataType {
    match ty.scalar() {
        Type::Integer => DataType::Integer,
        Type::Real => DataType::Real,
        Type::Logical => DataType::Logical,
        Type::Character => DataType::Character,
        Type::Text => DataType::Text,
        Type::Array(_, _) => unreachable!(),
    }
}

pub(super) fn parse_input(
    input: &str,
    ty: DataType,
    character_only: bool,
) -> Result<Value, String> {
    if character_only || ty == DataType::Character {
        return input
            .encode_utf16()
            .next()
            .filter(|unit| !(0xd800..=0xdfff).contains(unit))
            .map(Value::Character)
            .ok_or_else(|| "esperado um caractere representável em uma unidade UTF-16".to_owned());
    }
    if ty == DataType::Text {
        return Ok(Value::Text(input.to_owned()));
    }
    let input = input.trim();
    match ty {
        DataType::Integer => input
            .parse()
            .map(Value::Integer)
            .map_err(|_| "entrada não é um inteiro válido".to_owned()),
        DataType::Real => input
            .parse()
            .map(Value::Real)
            .map_err(|_| "entrada não é um número real válido".to_owned()),
        DataType::Logical => match input.to_lowercase().as_str() {
            "verdadeiro" => Ok(Value::Logical(true)),
            "falso" => Ok(Value::Logical(false)),
            _ => Err("entrada lógica deve ser 'verdadeiro' ou 'falso'".to_owned()),
        },
        DataType::Text => unreachable!(),
        DataType::Character => unreachable!(),
    }
}
