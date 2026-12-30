//! The little JSON the state and the answers need.

use std::fmt;

/// A JSON value.
#[derive(Clone, Debug, PartialEq)]
pub enum Json {
    /// `null`.
    Null,
    /// `true` or `false`.
    Bool(bool),
    /// A whole number.
    Int(i64),
    /// A number; one JSON has no form for is `null`.
    Num(f32),
    /// A text.
    Text(String),
    /// A list.
    List(Vec<Json>),
    /// An object.
    Map(Vec<(&'static str, Json)>),
}

impl Json {
    /// A list of `items`.
    pub fn list<T: Into<Self>>(items: impl IntoIterator<Item = T>) -> Self {
        Self::List(items.into_iter().map(Into::into).collect())
    }
}

macro_rules! whole {
    ($($kind:ty),*) => {
        $(impl From<$kind> for Json {
            fn from(value: $kind) -> Self {
                Self::Int(i64::from(value))
            }
        })*
    };
}
whole!(u8, u16, u32, i8, i16, i32, i64);

impl From<bool> for Json {
    fn from(value: bool) -> Self {
        Self::Bool(value)
    }
}
impl From<f32> for Json {
    fn from(value: f32) -> Self {
        Self::Num(value)
    }
}
impl From<String> for Json {
    fn from(value: String) -> Self {
        Self::Text(value)
    }
}
impl From<&str> for Json {
    fn from(value: &str) -> Self {
        Self::Text(value.to_owned())
    }
}
impl<T: Into<Self>> From<Option<T>> for Json {
    fn from(value: Option<T>) -> Self {
        value.map_or(Self::Null, Into::into)
    }
}
impl<T: Into<Self>> From<Vec<T>> for Json {
    fn from(value: Vec<T>) -> Self {
        Self::list(value)
    }
}
impl<T: Into<Self>, const N: usize> From<[T; N]> for Json {
    fn from(value: [T; N]) -> Self {
        Self::list(value)
    }
}

impl fmt::Display for Json {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Bool(value) => value.fmt(f),
            Self::Int(value) => value.fmt(f),
            Self::Num(value) if value.is_finite() => value.fmt(f),
            Self::Null | Self::Num(_) => f.write_str("null"),
            Self::Text(text) => f.write_str(&string(text)),
            Self::List(items) => {
                f.write_str("[")?;
                for (i, item) in items.iter().enumerate() {
                    if i > 0 {
                        f.write_str(",")?;
                    }
                    item.fmt(f)?;
                }
                f.write_str("]")
            }
            Self::Map(fields) => {
                f.write_str("{")?;
                for (i, (name, value)) in fields.iter().enumerate() {
                    if i > 0 {
                        f.write_str(",")?;
                    }
                    write!(f, "{}:{value}", string(name))?;
                }
                f.write_str("}")
            }
        }
    }
}

/// `{"name": value, ...}` as a [`Json`]; each value is anything that turns into one.
#[macro_export]
macro_rules! object {
    ($($name:literal: $value:expr),* $(,)?) => {
        $crate::Json::Map(vec![$(($name, $crate::Json::from($value))),*])
    };
}

/// `text` as a JSON string.
pub(crate) fn string(text: &str) -> String {
    use std::fmt::Write as _;
    let mut out = String::with_capacity(text.len().saturating_add(2));
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if u32::from(c) < 0x20 => {
                let _infallible = write!(out, "\\u{:04x}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// `value`, or `null` for one JSON has no form for.
pub(crate) fn number(value: f32) -> String {
    Json::Num(value).to_string()
}

#[cfg(test)]
mod tests {
    use super::{Json, number, string};

    #[test]
    fn text_is_escaped() {
        assert_eq!(string("C:\\a \"b\"\n"), r#""C:\\a \"b\"\u000a""#);
    }

    #[test]
    fn what_json_cannot_hold_is_null() {
        assert_eq!(number(f32::NAN), "null");
        assert_eq!(number(-1.5), "-1.5");
        assert_eq!(Json::from(None::<u32>).to_string(), "null");
    }

    #[test]
    fn an_object_holds_lists_and_objects() {
        let made =
            crate::object! { "a": 1_u32, "b": [1.5_f32, 2.0], "c": crate::object! { "d": "e" } };
        assert_eq!(made.to_string(), r#"{"a":1,"b":[1.5,2],"c":{"d":"e"}}"#);
    }
}
