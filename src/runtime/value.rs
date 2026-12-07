use std::cell::RefCell;
use std::fmt::Write as _;
use std::rc::Rc;

use crate::ast::Type;

#[derive(Clone, Debug)]
pub enum Value {
    Integer(i64),
    Real(f64),
    Logical(bool),
    Character(u16),
    Text(String),
    Array {
        ty: Type,
        values: Rc<RefCell<Vec<Rc<RefCell<Value>>>>>,
    },
    Unit,
}

impl Value {
    pub(crate) fn display(&self) -> String {
        let mut output = String::new();
        self.display_into(&mut output);
        output
    }

    pub(crate) fn display_into(&self, output: &mut String) {
        match self {
            Self::Integer(value) => write!(output, "{value}").expect("String writes cannot fail"),
            Self::Real(value) => write!(output, "{value}").expect("String writes cannot fail"),
            Self::Logical(true) => output.push_str("verdadeiro"),
            Self::Logical(false) => output.push_str("falso"),
            Self::Character(value) => {
                output.push(char::from_u32(u32::from(*value)).unwrap_or('\u{fffd}'))
            }
            Self::Text(value) => output.push_str(value),
            Self::Array { values, .. } => {
                values
                    .borrow()
                    .iter()
                    .enumerate()
                    .for_each(|(index, value)| {
                        if index > 0 {
                            output.push_str(", ");
                        }
                        value.borrow().display_into(output);
                    })
            }
            Self::Unit => {}
        }
    }

    pub(crate) fn as_integer(&self) -> Option<i64> {
        match self {
            Self::Integer(value) => Some(*value),
            _ => None,
        }
    }

    pub(crate) fn as_real(&self) -> Option<f64> {
        match self {
            Self::Integer(value) => Some(*value as f64),
            Self::Real(value) => Some(*value),
            _ => None,
        }
    }

    pub(crate) fn same(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Integer(left), Self::Integer(right)) => left == right,
            (Self::Integer(left), Self::Real(right)) => *left as f64 == *right,
            (Self::Real(left), Self::Integer(right)) => *left == *right as f64,
            (Self::Real(left), Self::Real(right)) => left == right,
            (Self::Logical(left), Self::Logical(right)) => left == right,
            (Self::Character(left), Self::Character(right)) => left == right,
            (Self::Text(left), Self::Text(right)) => left == right,
            (Self::Unit, Self::Unit) => true,
            (Self::Array { values: left, .. }, Self::Array { values: right, .. }) => {
                Rc::ptr_eq(left, right)
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod display_tests {
    use super::*;

    #[test]
    fn display_into_preserves_array_format_without_intermediate_strings() {
        let values = vec![
            Rc::new(RefCell::new(Value::Integer(12))),
            Rc::new(RefCell::new(Value::Text("á".to_owned()))),
            Rc::new(RefCell::new(Value::Character(u16::from(b'!')))),
        ];
        let value = Value::Array {
            ty: Type::Array(Box::new(Type::Integer), vec![Some(values.len())]),
            values: Rc::new(RefCell::new(values)),
        };
        let mut output = "value=".to_owned();

        value.display_into(&mut output);

        assert_eq!(output, "value=12, á, !");
        assert_eq!(value.display(), "12, á, !");
    }
}
