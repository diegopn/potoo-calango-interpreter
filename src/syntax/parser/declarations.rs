use super::*;

impl Parser {
    pub(super) fn routine(&mut self) -> Result<Routine, Vec<Diagnostic>> {
        let is_function = self.match_word("funcao");
        if !is_function {
            self.expect_word("procedimento")?;
        }
        let (return_type, name) = if is_function {
            let return_type = self.parse_type()?;
            let (name, _, _) = self.expect_identifier()?;
            (Some(return_type), name)
        } else {
            let (name, _, _) = self.expect_identifier()?;
            (None, name)
        };
        let location = self.previous().clone();
        let parameters = self.parameters()?;
        let terminator = if is_function {
            "fimFuncao"
        } else {
            "fimProcedimento"
        };
        let body = self.body(&[terminator])?;
        self.expect_word(terminator)?;
        Ok(Routine {
            name,
            return_type,
            parameters,
            body,
            line: location.line,
            column: location.column,
        })
    }

    pub(super) fn parameters(&mut self) -> Result<Vec<Parameter>, Vec<Diagnostic>> {
        self.expect_symbol("(")?;
        let mut parameters = Vec::new();
        if self.match_symbol(")") {
            return Ok(parameters);
        }
        loop {
            let by_reference = self.match_word("ref");
            let base = self.parse_type()?;
            let by_reference = by_reference || self.match_word("ref");
            let (name, line, column) = self.expect_identifier()?;
            if parameters
                .iter()
                .any(|parameter: &Parameter| parameter.name == name)
            {
                return Err(vec![Diagnostic::new(
                    DiagnosticKind::Syntax,
                    format!("o parâmetro '{name}' já foi declarado"),
                    line,
                    column,
                )]);
            }
            let dimensions = self.array_dimensions()?;
            let ty = Self::with_dimensions(base, dimensions);
            parameters.push(Parameter {
                name,
                ty,
                by_reference,
                line,
                column,
            });
            if self.match_symbol(")") {
                break;
            }
            self.expect_symbol(",")?;
        }
        Ok(parameters)
    }

    pub(super) fn declaration(&mut self) -> Result<Vec<VariableDeclaration>, Vec<Diagnostic>> {
        let base = self.parse_type()?;
        let mut declarations = Vec::new();
        loop {
            let (name, line, column) = self.expect_identifier()?;
            let ty = Self::with_dimensions(base.clone(), self.array_dimensions()?);
            declarations.push(VariableDeclaration {
                name,
                ty,
                line,
                column,
            });
            if !self.match_symbol(",") {
                break;
            }
        }
        self.expect_symbol(";")?;
        Ok(declarations)
    }

    pub(super) fn parse_type(&mut self) -> Result<Type, Vec<Diagnostic>> {
        let token = self.advance().clone();
        match token.kind {
            TokenKind::Word(word) => match word.as_str() {
                "inteiro" => Ok(Type::Integer),
                "real" => Ok(Type::Real),
                "logico" => Ok(Type::Logical),
                "caracter" => Ok(Type::Character),
                "texto" => Ok(Type::Text),
                _ => Err(vec![Diagnostic::new(
                    DiagnosticKind::Syntax,
                    format!("tipo Calango desconhecido '{word}'"),
                    token.line,
                    token.column,
                )]),
            },
            _ => Err(vec![Diagnostic::new(
                DiagnosticKind::Syntax,
                "esperado um tipo Calango",
                token.line,
                token.column,
            )]),
        }
    }

    pub(super) fn array_dimensions(&mut self) -> Result<Vec<Option<usize>>, Vec<Diagnostic>> {
        let mut dimensions = Vec::new();
        while self.match_symbol("[") {
            let size = if self.check_symbol("]") {
                None
            } else {
                Some(self.dimension_size()?)
            };
            self.expect_symbol("]")?;
            dimensions.push(size);
            if dimensions.len() > self.max_depth {
                return Err(vec![
                    self.error("dimensões excedem o limite de profundidade"),
                ]);
            }
        }
        Ok(dimensions)
    }

    pub(super) fn dimension_size(&mut self) -> Result<usize, Vec<Diagnostic>> {
        let token = self.advance().clone();
        let TokenKind::Integer(size) = token.kind else {
            return Err(vec![Diagnostic::new(
                DiagnosticKind::Syntax,
                "esperado um número inteiro positivo",
                token.line,
                token.column,
            )]);
        };
        size.parse().map_err(|_| {
            vec![Diagnostic::new(
                DiagnosticKind::Syntax,
                "número inteiro fora do limite",
                token.line,
                token.column,
            )]
        })
    }

    pub(super) fn with_dimensions(base: Type, dimensions: Vec<Option<usize>>) -> Type {
        if dimensions.is_empty() {
            base
        } else {
            Type::Array(Box::new(base), dimensions)
        }
    }
}
