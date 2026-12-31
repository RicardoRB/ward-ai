//! Reads the body of a stored entry, in the order [`super::write`] writes it.
use super::super::entry::{FileEntry, PackageInfo, StoredClass};
use super::super::wire::{Cursor, Decoded, NotAnEntry};
use crate::domain::types::holds::{Arg, Summary, Value};
use crate::domain::types::jtype::JType;
use crate::domain::types::opaque::Declaration;
use crate::domain::types::model::{AnnotationValues, Arity, JvmClass, JvmField, JvmMethod, Kind, OnlyReturn, RawEquals, TypeParam, Unresolved};
use std::sync::Arc;
use ward_analysis_api::domain::types::{ConstantValue, DeclaredCallable, DeclaredParameter};

/// The entry in `body`, which holds nothing else.
pub(super) fn entry(body: &str) -> Decoded<FileEntry> {
    let mut reader = Reader { cursor: Cursor::new(body) };
    let names = reader.strings_of()?;
    let classes = reader.list(Reader::stored)?;
    let declarations = reader.list(declaration)?;
    let package = reader.option(Reader::package)?;
    let callables = reader.list(Reader::callable)?;
    let written = reader.strings_of()?;
    let asked = reader.list(|reader| Ok((reader.string()?, reader.cursor.flag()?)))?;
    reader.cursor.at_end().then_some(FileEntry { names, classes, declarations, package, callables, written, asked }).ok_or(NotAnEntry)
}

struct Reader<'a> {
    cursor: Cursor<'a>,
}

// The values an entry is made of.
impl Reader<'_> {
    fn callable(&mut self) -> Decoded<DeclaredCallable> {
        let holder = self.string()?;
        let name = self.string()?;
        let extension = self.cursor.flag()?;
        let parameters = self.list(|reader| Ok(DeclaredParameter { name: reader.string()?, vararg: reader.cursor.flag()?, default: reader.cursor.flag()? }))?;
        Ok(DeclaredCallable { holder, name, extension, parameters })
    }

    fn string(&mut self) -> Decoded<String> {
        self.cursor.text().map(str::to_owned)
    }

    fn short(&mut self) -> Decoded<u16> {
        u16::try_from(self.cursor.wide()?).map_err(|_| NotAnEntry)
    }

    /// A count and as many items. Every item takes at least a byte, so a count beyond the text ends
    /// at its end, and nothing is allocated for it.
    fn list<T>(&mut self, mut read: impl FnMut(&mut Self) -> Decoded<T>) -> Decoded<Vec<T>> {
        let mut items = Vec::new();
        for _ in 0..self.cursor.number()? {
            items.push(read(self)?);
        }
        Ok(items)
    }

    fn option<T>(&mut self, read: impl FnOnce(&mut Self) -> Decoded<T>) -> Decoded<Option<T>> {
        self.cursor.flag()?.then(|| read(self)).transpose()
    }

    fn strings_of(&mut self) -> Decoded<Vec<String>> {
        self.list(Self::string)
    }
}

fn declaration(reader: &mut Reader<'_>) -> Decoded<Declaration> {
    Ok(Declaration { binary: reader.string()?, parent: reader.string()?, name: reader.string()?, textual: reader.cursor.flag()?, unshadowed: reader.strings_of()? })
}

// The classes and their members.
impl Reader<'_> {
    fn package(&mut self) -> Decoded<PackageInfo> {
        Ok(PackageInfo { name: self.string()?, annotations: self.strings_of()? })
    }

    fn stored(&mut self) -> Decoded<StoredClass> {
        Ok(StoredClass { class: Arc::new(self.class()?), digest: self.string()? })
    }

    fn class(&mut self) -> Decoded<JvmClass> {
        Ok(JvmClass {
            name: self.string()?,
            kind: self.kind()?,
            access: self.short()?,
            superclass: self.option(Self::ty)?,
            interfaces: self.list(Self::ty)?,
            type_params: self.list(Self::type_param)?,
            fields: self.list(Self::field)?,
            methods: self.list(Self::method)?,
            unresolved: self.list(unresolved)?,
            annotations: self.strings_of()?,
            annotation_values: self.values()?,
            member_classes: self.strings_of()?,
            sealed: self.cursor.flag()?,
            unresolved_supertype: self.cursor.flag()?,
        })
    }

    fn kind(&mut self) -> Decoded<Kind> {
        match self.cursor.letter()? {
            'c' => Ok(Kind::Class),
            'i' => Ok(Kind::Interface),
            'e' => Ok(Kind::Enum),
            'r' => Ok(Kind::Record),
            'a' => Ok(Kind::Annotation),
            _ => Err(NotAnEntry),
        }
    }

    fn values(&mut self) -> Decoded<AnnotationValues> {
        Ok(self.list(|reader| Ok((reader.string()?, reader.strings_of()?)))?.into_iter().collect())
    }

    fn type_param(&mut self) -> Decoded<TypeParam> {
        Ok(TypeParam { name: self.string()?, bounds: self.list(Self::ty)? })
    }

    fn field(&mut self) -> Decoded<JvmField> {
        Ok(JvmField {
            name: self.string()?,
            access: self.short()?,
            ty: self.ty()?,
            constant: self.option(Self::constant)?,
            annotations: self.strings_of()?,
        })
    }

    fn constant(&mut self) -> Decoded<ConstantValue> {
        match self.cursor.letter()? {
            's' => Ok(ConstantValue::Text(self.string()?)),
            'b' => Ok(ConstantValue::Bool(self.cursor.flag()?)),
            'l' => Ok(ConstantValue::Long(i64::from_le_bytes(self.cursor.wide()?.to_le_bytes()))),
            'd' => Ok(ConstantValue::Double(f64::from_bits(self.cursor.wide()?))),
            _ => Err(NotAnEntry),
        }
    }

    fn method(&mut self) -> Decoded<JvmMethod> {
        Ok(JvmMethod {
            name: self.string()?,
            access: self.short()?,
            type_params: self.list(Self::type_param)?,
            params: self.list(Self::ty)?,
            returns: self.ty()?,
            thrown: self.list(Self::ty)?,
            annotations: self.strings_of()?,
            param_annotations: self.list(Self::strings_of)?,
            compatible_with: self.strings_of()?,
            annotation_values: self.values()?,
            param_names: self.strings_of()?,
            equals: self.option(Self::equals)?,
            holds: self.option(Self::summary)?.map(Arc::new),
        })
    }

    fn equals(&mut self) -> Decoded<RawEquals> {
        let only = self.option(|reader| match reader.cursor.letter()? {
            'i' => Ok(OnlyReturn::Identity),
            's' => Ok(OnlyReturn::AsksSuper),
            _ => Err(NotAnEntry),
        })?;
        Ok(RawEquals { only, compares_class: self.cursor.flag()?, requires_super: self.cursor.flag()?, accepts: self.strings_of()?, accessors: self.strings_of()? })
    }
}

// The types and what a body holds.
impl Reader<'_> {
    fn ty(&mut self) -> Decoded<JType> {
        match self.cursor.letter()? {
            'p' => Ok(JType::Primitive(self.string()?)),
            'c' => Ok(JType::Class { name: self.string()?, args: self.list(Self::ty)? }),
            'a' => Ok(JType::Array(Box::new(self.ty()?))),
            'v' => Ok(JType::Var(self.string()?)),
            'w' => Ok(JType::Wildcard { bound: self.option(Self::ty)?.map(Box::new), upper: self.cursor.flag()? }),
            _ => Err(NotAnEntry),
        }
    }

    fn summary(&mut self) -> Decoded<Summary> {
        match self.cursor.letter()? {
            'r' => Ok(Summary::Returns(self.list(Self::value)?)),
            'a' => Ok(Summary::Assigns(self.list(Self::value)?)),
            _ => Err(NotAnEntry),
        }
    }

    fn value(&mut self) -> Decoded<Value> {
        match self.cursor.letter()? {
            'p' => Ok(Value::Parameter(self.cursor.number()?)),
            'f' => Ok(Value::Field),
            'n' => Ok(Value::New { class: self.string()?, args: self.list(Self::arg)? }),
            'd' => Ok(Value::Delegate { to_super: self.cursor.flag()?, args: self.list(Self::arg)? }),
            'c' => Ok(Value::Call { name: self.string()?, args: self.list(Self::arg)? }),
            'l' => Ok(Value::Plain),
            'u' => Ok(Value::Unknown),
            _ => Err(NotAnEntry),
        }
    }

    fn arg(&mut self) -> Decoded<Arg> {
        Ok(Arg { value: self.value()?, ty: self.option(Self::ty)? })
    }
}

fn unresolved(reader: &mut Reader<'_>) -> Decoded<Unresolved> {
    let name = reader.string()?;
    let arity = Arity { least: reader.cursor.number()?, most: reader.option(|each| each.cursor.number())? };
    Ok(Unresolved { name, arity })
}
