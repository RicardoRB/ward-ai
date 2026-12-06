//! Reads the type signatures and descriptors of class files (JVMS 4.7.9.1).
use super::jtype::JType;
use super::model::TypeParam;

/// A cursor over a signature.
pub(super) struct Signature<'a> {
    text: &'a [u8],
    at: usize,
}

impl<'a> Signature<'a> {
    pub(super) fn new(text: &'a str) -> Self {
        Self { text: text.as_bytes(), at: 0 }
    }

    fn peek(&self) -> Option<u8> {
        self.text.get(self.at).copied()
    }

    fn next(&mut self) -> Option<u8> {
        let byte = self.peek()?;
        self.at += 1;
        Some(byte)
    }

    fn until(&mut self, stops: &[u8]) -> String {
        let start = self.at;
        while self.peek().is_some_and(|byte| !stops.contains(&byte)) {
            self.at += 1;
        }
        String::from_utf8_lossy(&self.text[start..self.at]).into_owned()
    }

    /// `<T:Bound;U::Interface;>`, or none when the signature has no type parameters.
    pub(super) fn type_params(&mut self) -> Vec<TypeParam> {
        let mut params = Vec::new();
        if self.peek() != Some(b'<') {
            return params;
        }
        self.at += 1;
        while self.peek().is_some_and(|byte| byte != b'>') {
            let name = self.until(b":");
            let mut bounds = Vec::new();
            while self.peek() == Some(b':') {
                self.at += 1;
                if self.peek() != Some(b':') {
                    bounds.extend(self.ty());
                }
            }
            params.push(TypeParam { name, bounds });
        }
        self.at += 1;
        params
    }

    /// One type: a primitive, a class, a type variable or an array.
    pub(super) fn ty(&mut self) -> Option<JType> {
        match self.next()? {
            b'L' => Some(self.class()),
            b'T' => {
                let name = self.until(b";");
                self.at += 1;
                Some(JType::Var(name))
            }
            b'[' => self.ty().map(|component| JType::Array(Box::new(component))),
            code => primitive(code),
        }
    }

    fn class(&mut self) -> JType {
        let mut name = self.until(b"<;.").replace('/', ".");
        let mut args = Vec::new();
        loop {
            if self.peek() == Some(b'<') {
                args = self.arguments();
            }
            match self.next() {
                Some(b'.') => {
                    name = format!("{name}${}", self.until(b"<;."));
                    args = Vec::new();
                }
                _ => break,
            }
        }
        JType::Class { name, args }
    }

    fn arguments(&mut self) -> Vec<JType> {
        self.at += 1;
        let mut args = Vec::new();
        while self.peek().is_some_and(|byte| byte != b'>') {
            match self.peek() {
                Some(b'*') => {
                    self.at += 1;
                    args.push(JType::Wildcard { bound: None, upper: true });
                }
                Some(sign @ (b'+' | b'-')) => {
                    self.at += 1;
                    let bound = self.ty().map(Box::new);
                    args.push(JType::Wildcard { bound, upper: sign == b'+' });
                }
                _ => args.extend(self.ty()),
            }
        }
        self.at += 1;
        args
    }

    /// `(params)return^throws`: the parameters, the return type and the thrown types.
    pub(super) fn method(&mut self) -> Option<(Vec<JType>, JType, Vec<JType>)> {
        self.at += 1;
        let mut params = Vec::new();
        while self.peek().is_some_and(|byte| byte != b')') {
            params.push(self.ty()?);
        }
        self.at += 1;
        let returns = self.ty()?;
        let mut thrown = Vec::new();
        while self.peek() == Some(b'^') {
            self.at += 1;
            thrown.extend(self.ty());
        }
        Some((params, returns, thrown))
    }
}

fn primitive(code: u8) -> Option<JType> {
    let name = match code {
        b'B' => "byte",
        b'C' => "char",
        b'D' => "double",
        b'F' => "float",
        b'I' => "int",
        b'J' => "long",
        b'S' => "short",
        b'Z' => "boolean",
        b'V' => "void",
        _ => return None,
    };
    Some(JType::primitive(name))
}
