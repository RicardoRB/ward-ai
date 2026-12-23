//! The declarations of a package file as bytes, in the format of 0.12.x's `DeclCodec` (Java
//! `DataOutputStream`: big-endian integers and modified UTF-8 strings), with the type predicate of a
//! signature added in version 2. A type reads back without its scope, as in 0.12.x.

use super::model::{Decl, DeclKind, Export, FileDecls, Guard, Header, Import, Member, Param, Sig, TsType};
use std::collections::BTreeMap;
use std::sync::Arc;

/// The bytes of a unit that the modified UTF-8 writes in three.
const THREE_BYTE_WIDTH: usize = 3;

const VERSION: i32 = 3;
const NAMED: u8 = 0;
const UNION: u8 = 1;
const INTER: u8 = 2;
const ARR: u8 = 3;
const TUPLE: u8 = 4;
const FN: u8 = 5;
const OBJ: u8 = 6;
const UNKNOWN: u8 = 7;
const KINDS: [DeclKind; 7] = [DeclKind::Interface, DeclKind::Class, DeclKind::Enum, DeclKind::Alias, DeclKind::Function, DeclKind::Variable, DeclKind::Namespace];

/// The bytes of `decls`, or none when a text is too long for the format.
pub fn encode(decls: &FileDecls) -> Option<Vec<u8>> {
    let mut out = Out(Vec::new());
    out.int(VERSION);
    out.bool(decls.is_module);
    out.list(&decls.references, |out, text| out.text(text))?;
    out.list(&decls.imports.iter().collect::<Vec<_>>(), |out, (local, import)| {
        out.text(local)?;
        out.text(&import.specifier)?;
        out.text(&import.member)
    })?;
    out.decls(&decls.decls)?;
    out.list(&decls.exports, |out, export| {
        out.text(&export.exported)?;
        out.text(&export.local)?;
        out.text(&export.specifier)
    })?;
    out.list(&decls.modules.iter().collect::<Vec<_>>(), |out, (name, body)| {
        out.text(name)?;
        out.decls(body)
    })?;
    Some(out.0)
}

/// The declarations of `bytes`, or none when they are of another version or corrupt.
pub fn decode(bytes: &[u8]) -> Option<FileDecls> {
    let mut input = In(bytes);
    if input.int()? != VERSION {
        return None;
    }
    let is_module = input.bool()?;
    let references = input.list(In::text)?;
    let imports: BTreeMap<String, Import> = input.list(|input| Some((input.text()?, Import { specifier: input.text()?, member: input.text()? })))?.into_iter().collect();
    let decls = input.decls()?;
    let exports = input.list(|input| Some(Export { exported: input.text()?, local: input.text()?, specifier: input.text()? }))?;
    let modules = input.list(|input| Some((input.text()?, input.decls()?)))?.into_iter().collect();
    Some(FileDecls { is_module, imports, decls, exports, modules, references })
}

struct Out(Vec<u8>);

impl Out {
    fn int(&mut self, value: i32) {
        self.0.extend_from_slice(&value.to_be_bytes());
    }

    fn bool(&mut self, value: bool) {
        self.0.push(u8::from(value));
    }

    fn len(&mut self, count: usize) -> Option<()> {
        self.int(i32::try_from(count).ok()?);
        Some(())
    }

    /// Modified UTF-8 after its byte length: NUL is two bytes, a code point above the basic plane is
    /// its two surrogates of three bytes each.
    fn text(&mut self, text: &str) -> Option<()> {
        let mut bytes = Vec::with_capacity(text.len());
        for unit in text.encode_utf16() {
            match unit {
                1..=0x7F => bytes.push(unit as u8),
                0 | 0x80..=0x7FF => bytes.extend_from_slice(&[0xC0 | (unit >> 6) as u8, 0x80 | (unit & 0x3F) as u8]),
                _ => bytes.extend_from_slice(&[0xE0 | (unit >> 12) as u8, 0x80 | ((unit >> 6) & 0x3F) as u8, 0x80 | (unit & 0x3F) as u8]),
            }
        }
        self.0.extend_from_slice(&u16::try_from(bytes.len()).ok()?.to_be_bytes());
        self.0.extend_from_slice(&bytes);
        Some(())
    }

    fn list<T>(&mut self, values: &[T], mut write: impl FnMut(&mut Self, &T) -> Option<()>) -> Option<()> {
        self.len(values.len())?;
        values.iter().try_for_each(|value| write(self, value))
    }
}

/// Writing declarations.
impl Out {
    fn decls(&mut self, decls: &[Arc<Decl>]) -> Option<()> {
        self.list(decls, |out, decl| out.decl(decl))
    }

    fn decl(&mut self, decl: &Decl) -> Option<()> {
        self.len(KINDS.iter().position(|kind| *kind == decl.kind)?)?;
        self.text(&decl.name)?;
        self.header(&decl.header)?;
        self.list(&decl.members, Self::member)?;
        self.ty(&decl.ty)?;
        self.decls(&decl.body)?;
        self.int(i32::try_from(decl.flags).ok()?);
        Some(())
    }

    fn header(&mut self, header: &Header) -> Option<()> {
        self.list(&header.type_params, |out, text| out.text(text))?;
        self.list(&header.extends_types, Self::ty)?;
        self.list(&header.implements_types, Self::ty)?;
        self.list(&header.calls, Self::sig)?;
        self.list(&header.constructs, Self::sig)?;
        self.list(&header.decorators, |out, text| out.text(text))
    }

    fn member(&mut self, member: &Member) -> Option<()> {
        self.text(&member.name)?;
        self.ty(&member.ty)?;
        self.list(&member.sigs, Self::sig)?;
        self.int(i32::try_from(member.flags).ok()?);
        self.list(&member.decorators, |out, text| out.text(text))
    }

    fn sig(&mut self, sig: &Sig) -> Option<()> {
        self.list(&sig.type_params, |out, text| out.text(text))?;
        self.list(&sig.params, Self::param)?;
        self.ty(&sig.returns)?;
        self.bool(sig.guard.is_some());
        sig.guard.as_ref().map_or(Some(()), |guard| {
            self.text(&guard.param)?;
            self.ty(&guard.ty)
        })
    }

    fn param(&mut self, param: &Param) -> Option<()> {
        self.text(&param.name)?;
        self.ty(&param.ty)?;
        self.bool(param.optional);
        self.bool(param.rest);
        Some(())
    }

    fn ty(&mut self, ty: &TsType) -> Option<()> {
        match ty {
            TsType::Named(name, args, _) => {
                self.0.push(NAMED);
                self.text(name)?;
                self.list(args, Self::ty)
            }
            TsType::Union(parts) => self.tagged(UNION, parts),
            TsType::Inter(parts) => self.tagged(INTER, parts),
            TsType::Tuple(parts) => self.tagged(TUPLE, parts),
            TsType::Arr(element) => {
                self.0.push(ARR);
                self.ty(element)
            }
            TsType::Fn(sig) => {
                self.0.push(FN);
                self.sig(sig)
            }
            TsType::Obj(members) => {
                self.0.push(OBJ);
                self.list(members, Self::member)
            }
            TsType::Typeof(..) | TsType::Unknown => {
                self.0.push(UNKNOWN);
                Some(())
            }
        }
    }

    fn tagged(&mut self, tag: u8, parts: &[TsType]) -> Option<()> {
        self.0.push(tag);
        self.list(parts, Self::ty)
    }
}

struct In<'b>(&'b [u8]);

impl In<'_> {
    fn take(&mut self, count: usize) -> Option<&[u8]> {
        let (taken, rest) = self.0.split_at_checked(count)?;
        self.0 = rest;
        Some(taken)
    }

    fn byte(&mut self) -> Option<u8> {
        self.take(1).map(|bytes| bytes[0])
    }

    fn int(&mut self) -> Option<i32> {
        Some(i32::from_be_bytes(self.take(size_of::<i32>())?.try_into().ok()?))
    }

    fn count(&mut self) -> Option<usize> {
        usize::try_from(self.int()?).ok()
    }

    fn bool(&mut self) -> Option<bool> {
        self.byte().map(|byte| byte != 0)
    }

    fn text(&mut self) -> Option<String> {
        let length = usize::from(u16::from_be_bytes(self.take(2)?.try_into().ok()?));
        let bytes = self.take(length)?;
        let mut units = Vec::with_capacity(length);
        let mut index = 0;
        while index < bytes.len() {
            let first = u16::from(bytes[index]);
            let (unit, width) = match first {
                0..=0x7F => (first, 1),
                0xC0..=0xDF => ((first & 0x1F) << 6 | u16::from(*bytes.get(index + 1)? & 0x3F), 2),
                0xE0..=0xEF => ((first & 0x0F) << 12 | u16::from(*bytes.get(index + 1)? & 0x3F) << 6 | u16::from(*bytes.get(index + 2)? & 0x3F), THREE_BYTE_WIDTH),
                _ => return None,
            };
            units.push(unit);
            index += width;
        }
        String::from_utf16(&units).ok()
    }

    fn list<T>(&mut self, mut read: impl FnMut(&mut Self) -> Option<T>) -> Option<Vec<T>> {
        let count = self.count()?;
        // A corrupt count cannot ask for more entries than there are bytes left.
        (count <= self.0.len()).then_some(())?;
        (0..count).map(|_| read(self)).collect()
    }
}

/// Reading declarations.
impl In<'_> {
    fn decls(&mut self) -> Option<Vec<Arc<Decl>>> {
        self.list(|input| input.decl().map(Arc::new))
    }

    fn decl(&mut self) -> Option<Decl> {
        let kind = *KINDS.get(self.count()?)?;
        let name = self.text()?;
        let header = self.header()?;
        let members = self.list(In::member)?;
        let ty = self.ty()?;
        let body = self.decls()?;
        let flags = u32::try_from(self.int()?).ok()?;
        Some(Decl { kind, name, header, members, ty, body, flags })
    }

    fn header(&mut self) -> Option<Header> {
        Some(Header {
            type_params: self.list(In::text)?,
            extends_types: self.list(In::ty)?,
            implements_types: self.list(In::ty)?,
            calls: self.list(In::sig)?,
            constructs: self.list(In::sig)?,
            decorators: self.list(In::text)?,
        })
    }

    fn member(&mut self) -> Option<Member> {
        Some(Member { name: self.text()?, ty: self.ty()?, sigs: self.list(In::sig)?, flags: u32::try_from(self.int()?).ok()?, decorators: self.list(In::text)? })
    }

    fn sig(&mut self) -> Option<Sig> {
        let (type_params, params, returns) = (self.list(In::text)?, self.list(In::param)?, self.ty()?);
        let guard = if self.bool()? { Some(Box::new(Guard { param: self.text()?, ty: self.ty()? })) } else { None };
        Some(Sig { type_params, params, returns, guard })
    }

    fn param(&mut self) -> Option<Param> {
        Some(Param { name: self.text()?, ty: self.ty()?, optional: self.bool()?, rest: self.bool()? })
    }

    fn ty(&mut self) -> Option<TsType> {
        Some(match self.byte()? {
            NAMED => TsType::Named(self.text()?, self.list(In::ty)?, None),
            UNION => TsType::Union(self.list(In::ty)?),
            INTER => TsType::Inter(self.list(In::ty)?),
            TUPLE => TsType::Tuple(self.list(In::ty)?),
            ARR => TsType::Arr(Box::new(self.ty()?)),
            FN => TsType::Fn(Box::new(self.sig()?)),
            OBJ => TsType::Obj(self.list(In::member)?),
            _ => TsType::Unknown,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modified_utf8_matches_java_for_nul_and_supplementary_code_points() {
        let mut out = Out(Vec::new());
        out.text("a\0é😀").unwrap();
        assert_eq!(out.0, [0, 11, b'a', 0xC0, 0x80, 0xC3, 0xA9, 0xED, 0xA0, 0xBD, 0xED, 0xB8, 0x80]);
        assert_eq!(In(&out.0).text().as_deref(), Some("a\0é😀"));
        assert!(Out(Vec::new()).text(&"x".repeat(70_000)).is_none());
    }

    #[test]
    fn declarations_read_back_as_they_were_written_and_corrupt_bytes_read_as_none() {
        let sig = Sig { type_params: vec!["T".into()], params: vec![Param { name: "v".into(), ty: TsType::named("T"), optional: true, rest: false }], returns: TsType::Arr(Box::new(TsType::named("T"))), guard: Some(Box::new(Guard { param: "v".into(), ty: TsType::named("T") })) };
        let member = Member { name: "m".into(), ty: TsType::Union(vec![TsType::named("a"), TsType::Tuple(vec![])]), sigs: vec![sig.clone()], flags: 3, decorators: vec!["D".into()] };
        let decl = Arc::new(Decl {
            kind: DeclKind::Class,
            name: "C".into(),
            header: Header { type_params: vec!["T".into()], extends_types: vec![TsType::Inter(vec![])], implements_types: vec![], calls: vec![sig.clone()], constructs: vec![], decorators: vec![] },
            members: vec![member.clone()],
            ty: TsType::Obj(vec![member]),
            body: vec![],
            flags: 9,
        });
        let decls = FileDecls {
            is_module: true,
            imports: BTreeMap::from([("x".into(), Import { specifier: "p".into(), member: "y".into() })]),
            decls: vec![Arc::clone(&decl)],
            exports: vec![Export { exported: "e".into(), local: "l".into(), specifier: String::new() }],
            modules: BTreeMap::from([("m".into(), vec![decl])]),
            references: vec!["lib:es5".into()],
        };
        let bytes = encode(&decls).unwrap();
        assert_eq!(decode(&bytes), Some(decls));
        assert_eq!(decode(&bytes[..bytes.len() - 1]), None);
        assert_eq!(decode(&[0, 0, 0, 2]), None);
        assert_eq!(decode(&[0, 0, 0, 1, 1, 0x7F, 0xFF, 0xFF, 0xFF]), None);
    }
}
