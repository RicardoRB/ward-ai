use serde::de::Visitor;

struct Text;

impl<'de> Visitor<'de> for Text {
    type Value = String;

    fn visit_string<E>(self, value: String) -> Result<String, E> {
        Ok(value)
    }
}
