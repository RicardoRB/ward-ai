use serde::de::Visitor;

struct Text;

impl<'de> Visitor<'de> for Text {
    type Value = String;

    fn visit_str<E>(self, value: &str) -> Result<String, E> {
        Ok(value.to_owned())
    }

    fn visit_string<E>(self, value: String) -> Result<String, E> {
        Ok(value)
    }
}

struct Mine;

impl Local for Mine {
    fn visit_string(&self) {}
}
