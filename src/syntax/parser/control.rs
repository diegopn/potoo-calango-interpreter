use super::*;

impl Parser {
    pub(super) fn if_statement(&mut self) -> Result<StatementKind, Vec<Diagnostic>> {
        let condition = self.condition()?;
        self.expect_word("entao")?;
        let mut branches = vec![(condition, self.body(&["senaoSe", "senao", "fimSe"])?)];
        while self.match_word("senaoSe") {
            let condition = self.condition()?;
            self.expect_word("entao")?;
            branches.push((condition, self.body(&["senaoSe", "senao", "fimSe"])?));
        }
        let otherwise = if self.match_word("senao") {
            self.body(&["fimSe"])?
        } else {
            Vec::new()
        };
        self.expect_word("fimSe")?;
        Ok(StatementKind::If {
            branches,
            otherwise,
        })
    }

    pub(super) fn while_statement(&mut self) -> Result<StatementKind, Vec<Diagnostic>> {
        let condition = self.condition()?;
        self.expect_word("faca")?;
        let body = self.body(&["fimEnquanto"])?;
        self.expect_word("fimEnquanto")?;
        Ok(StatementKind::While { condition, body })
    }

    pub(super) fn do_while_statement(&mut self) -> Result<StatementKind, Vec<Diagnostic>> {
        let body = self.do_while_body()?;
        self.expect_word("enquanto")?;
        let condition = self.condition()?;
        self.expect_symbol(";")?;
        Ok(StatementKind::DoWhile { body, condition })
    }

    pub(super) fn do_while_body(&mut self) -> Result<Vec<Statement>, Vec<Diagnostic>> {
        let mut statements = Vec::new();
        while !self.is_end() && !self.is_do_while_terminator() {
            if self.match_symbol(";") {
                continue;
            }
            statements.push(self.statement()?);
        }
        if self.is_end() {
            return Err(vec![
                self.error("esperado enquanto antes do fim do arquivo"),
            ]);
        }
        Ok(statements)
    }

    pub(super) fn is_do_while_terminator(&mut self) -> bool {
        let start = self.index;
        let depth = self.depth;
        let is_terminator =
            self.match_word("enquanto") && self.condition().is_ok() && self.check_symbol(";");
        self.index = start;
        self.depth = depth;
        is_terminator
    }

    pub(super) fn for_statement(&mut self) -> Result<StatementKind, Vec<Diagnostic>> {
        let parenthesized = self.match_symbol("(");
        let (variable, _, _) = self.expect_identifier()?;
        self.expect_word("de")?;
        let start = self.expression()?;
        self.expect_word("ate")?;
        let end = self.expression()?;
        self.expect_word("passo")?;
        let step = self.expression()?;
        if parenthesized {
            self.expect_symbol(")")?;
        }
        self.expect_word("faca")?;
        let body = self.body(&["fimPara"])?;
        self.expect_word("fimPara")?;
        Ok(StatementKind::For {
            variable,
            start,
            end,
            step,
            body,
        })
    }

    pub(super) fn choose_statement(&mut self) -> Result<StatementKind, Vec<Diagnostic>> {
        let value = self.condition()?;
        let mut cases = Vec::new();
        while self.match_word("caso") {
            let candidate = self.expression()?;
            let body = self.body(&["caso", "outroCaso", "fimEscolha"])?;
            cases.push((candidate, body));
        }
        let otherwise = if self.match_word("outroCaso") {
            self.body(&["fimEscolha"])?
        } else {
            Vec::new()
        };
        self.expect_word("fimEscolha")?;
        if cases.is_empty() && otherwise.is_empty() {
            return Err(vec![
                self.error("'escolha' precisa conter pelo menos um 'caso'"),
            ]);
        }
        Ok(StatementKind::Choose {
            value,
            cases,
            otherwise,
        })
    }
}
