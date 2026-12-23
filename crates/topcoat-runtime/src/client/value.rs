use std::fmt::Write;

use crate::ClientType;

/// A [`ClientType`] whose values can be sent to the browser.
pub trait ClientValue: ClientType {
    /// Appends this value to `out` as JSON.
    fn encode(&self, out: &mut String);
}

impl ClientValue for bool {
    fn encode(&self, out: &mut String) {
        out.push_str(if *self { "true" } else { "false" });
    }
}

impl ClientValue for i32 {
    fn encode(&self, out: &mut String) {
        let _ = write!(out, "{self}");
    }
}

impl ClientValue for u32 {
    fn encode(&self, out: &mut String) {
        let _ = write!(out, "{self}");
    }
}

/// JSON has no NaN and no infinities. They are written as strings that the
/// JavaScript `Number` function understands.
impl ClientValue for f64 {
    fn encode(&self, out: &mut String) {
        if self.is_nan() {
            out.push_str("\"NaN\"");
        } else if self.is_infinite() {
            out.push_str(if *self > 0.0 {
                "\"Infinity\""
            } else {
                "\"-Infinity\""
            });
        } else {
            let _ = write!(out, "{self}");
        }
    }
}

impl ClientValue for String {
    fn encode(&self, out: &mut String) {
        out.push_str(&serde_json::to_string(self).expect("a string is always valid JSON"));
    }
}

impl<T: ClientValue> ClientValue for Vec<T> {
    fn encode(&self, out: &mut String) {
        out.push('[');
        for (index, value) in self.iter().enumerate() {
            if index > 0 {
                out.push(',');
            }
            value.encode(out);
        }
        out.push(']');
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn encoded(value: &impl ClientValue) -> serde_json::Value {
        let mut out = String::new();
        value.encode(&mut out);
        serde_json::from_str(&out).unwrap()
    }

    #[test]
    fn nested_lists_and_special_characters_are_valid_json() {
        let value = vec![vec!["a \"b\"\n".to_owned(), String::new()], vec![]];
        assert_eq!(encoded(&value), json!([["a \"b\"\n", ""], []]));
    }

    #[test]
    fn floats_without_a_json_number_are_strings() {
        let value = vec![1.5, f64::NAN, f64::INFINITY, f64::NEG_INFINITY];
        assert_eq!(
            encoded(&value),
            json!([1.5, "NaN", "Infinity", "-Infinity"]),
        );
    }
}
