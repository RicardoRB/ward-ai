//! Reads a class file (JVMS chapter 4) into a [`JvmClass`]: the members, generic signatures,
//! visible annotations and constants the typer needs. Code, debug tables and invisible
//! annotations are skipped.
use super::bytecode;
use super::jtype::JType;
use super::model::{AnnotationValues, COMPATIBLE_WITH, JvmClass, JvmField, JvmMethod, Kind};
use super::signature::Signature;
use ward_analysis_api::domain::types::ConstantValue;

/// The bytes of a four byte unsigned number.
const U4_BYTES: usize = 4;
/// The constant pool tags of a `long` and a `double`, which take two slots.
const LONG_TAG: u8 = 5;
const DOUBLE_TAG: u8 = 6;
/// The bytes that follow the tag of the constant pool entries that are skipped.
const REFERENCE_ENTRY_BYTES: usize = 4;
const METHOD_HANDLE_BYTES: usize = 3;
const INDEX_ENTRY_BYTES: usize = 2;
/// The bytes of the minor and the major version.
const VERSION_BYTES: usize = 4;

const MAGIC: u32 = 0xCAFE_BABE;
const INTERFACE: u16 = 0x0200;
const ANNOTATION: u16 = 0x2000;
const ENUM: u16 = 0x4000;

enum Entry {
    Utf8(String),
    Class(u16),
    Text(u16),
    Method(u16, u16),
    NameAndType(u16, u16),
    Int(i64),
    Float(f64),
    Other,
}

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, count: usize) -> Option<&'a [u8]> {
        let end = self.at.checked_add(count)?;
        let slice = self.bytes.get(self.at..end)?;
        self.at = end;
        Some(slice)
    }

    fn u1(&mut self) -> Option<u8> {
        self.take(1).map(|b| b[0])
    }

    fn u2(&mut self) -> Option<u16> {
        self.take(2).map(|b| u16::from_be_bytes([b[0], b[1]]))
    }

    fn u4(&mut self) -> Option<u32> {
        self.take(U4_BYTES).map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn u8(&mut self) -> Option<u64> {
        let high = u64::from(self.u4()?);
        Some(high << 32 | u64::from(self.u4()?))
    }
}

/// The constants of a class, by index; long and double take two slots.
struct Pool(Vec<Entry>);

impl Pool {
    fn read(reader: &mut Reader<'_>) -> Option<Self> {
        let count = usize::from(reader.u2()?);
        let mut entries = vec![Entry::Other];
        while entries.len() < count {
            let tag = reader.u1()?;
            entries.push(entry(reader, tag)?);
            if tag == LONG_TAG || tag == DOUBLE_TAG {
                entries.push(Entry::Other);
            }
        }
        Some(Self(entries))
    }

    fn utf8(&self, index: u16) -> Option<&str> {
        match self.0.get(usize::from(index))? {
            Entry::Utf8(text) => Some(text),
            _ => None,
        }
    }

    fn class_name(&self, index: u16) -> Option<String> {
        match self.0.get(usize::from(index))? {
            Entry::Class(name) => self.utf8(*name).map(|text| text.replace('/', ".")),
            _ => None,
        }
    }

    /// The method an entry refers to: its class, name and descriptor.
    fn method_ref(&self, index: u16) -> Option<bytecode::MethodRef> {
        let Entry::Method(class, signature) = self.0.get(usize::from(index))? else { return None };
        let Entry::NameAndType(name, descriptor) = self.0.get(usize::from(*signature))? else { return None };
        Some(bytecode::MethodRef { owner: self.class_name(*class)?, name: self.utf8(*name)?.to_owned(), descriptor: self.utf8(*descriptor)?.to_owned() })
    }

    /// The text of a numeric constant, none for any other entry.
    fn number(&self, index: u16) -> Option<String> {
        match self.0.get(usize::from(index))? {
            Entry::Int(value) => Some(value.to_string()),
            Entry::Float(value) => Some(value.to_string()),
            _ => None,
        }
    }

    fn constant(&self, index: u16, descriptor: &str) -> Option<ConstantValue> {
        match self.0.get(usize::from(index))? {
            Entry::Int(value) if descriptor == "Z" => Some(ConstantValue::Bool(*value != 0)),
            Entry::Int(value) => Some(ConstantValue::Long(*value)),
            Entry::Float(value) => Some(ConstantValue::Double(*value)),
            Entry::Text(text) => self.utf8(*text).map(|s| ConstantValue::Text(s.to_owned())),
            _ => None,
        }
    }
}

fn entry(reader: &mut Reader<'_>, tag: u8) -> Option<Entry> {
    Some(match tag {
        1 => {
            let length = usize::from(reader.u2()?);
            Entry::Utf8(String::from_utf8_lossy(reader.take(length)?).into_owned())
        }
        3 => Entry::Int(i64::from(reader.u4()? as i32)),
        4 => Entry::Float(f64::from(f32::from_bits(reader.u4()?))),
        LONG_TAG => Entry::Int(reader.u8()? as i64),
        DOUBLE_TAG => Entry::Float(f64::from_bits(reader.u8()?)),
        7 => Entry::Class(reader.u2()?),
        8 => Entry::Text(reader.u2()?),
        10 | 11 => Entry::Method(reader.u2()?, reader.u2()?),
        12 => Entry::NameAndType(reader.u2()?, reader.u2()?),
        9 | 17 | 18 => skip(reader, REFERENCE_ENTRY_BYTES)?,
        15 => skip(reader, METHOD_HANDLE_BYTES)?,
        16 | 19 | 20 => skip(reader, INDEX_ENTRY_BYTES)?,
        _ => return None,
    })
}

fn skip(reader: &mut Reader<'_>, count: usize) -> Option<Entry> {
    reader.take(count).map(|_| Entry::Other)
}

/// The class a class file declares, none when the bytes are not a readable class file.
pub(super) fn read(bytes: &[u8]) -> Option<JvmClass> {
    let mut reader = Reader { bytes, at: 0 };
    (reader.u4()? == MAGIC).then_some(())?;
    reader.take(VERSION_BYTES)?;
    let pool = Pool::read(&mut reader)?;
    let access = reader.u2()?;
    let name = pool.class_name(reader.u2()?)?;
    let superclass = pool.class_name(reader.u2()?).map(|n| JType::class(&n));
    let interfaces = (0..reader.u2()?)
        .map(|_| reader.u2().and_then(|i| pool.class_name(i)).map(|n| JType::class(&n)))
        .collect::<Option<Vec<_>>>()?;
    let fields = members(&mut reader, &pool, field)?;
    let (methods, bodies): (Vec<JvmMethod>, Vec<Option<&[u8]>>) = members(&mut reader, &pool, method_with_code)?.into_iter().unzip();
    let attributes = attributes(&mut reader, &pool)?;
    let mut class = JvmClass {
        kind: kind_of(access, superclass.as_ref()),
        access,
        superclass,
        interfaces,
        type_params: Vec::new(),
        fields,
        methods,
        unresolved_methods: 0,
        unresolved_supertypes: 0,
        annotations: Vec::new(),
        annotation_values: AnnotationValues::new(),
        member_classes: Vec::new(),
        sealed: false,
        unresolved_supertype: false,
        name,
    };
    apply(&mut class, &attributes, &pool);
    read_equals(&mut class, &bodies, &pool);
    Some(class)
}

fn kind_of(access: u16, superclass: Option<&JType>) -> Kind {
    if access & ANNOTATION != 0 {
        Kind::Annotation
    } else if access & INTERFACE != 0 {
        Kind::Interface
    } else if access & ENUM != 0 {
        Kind::Enum
    } else if superclass.is_some_and(|s| s.is_named("java.lang.Record")) {
        Kind::Record
    } else {
        Kind::Class
    }
}

type Attributes<'a> = Vec<(String, &'a [u8])>;

fn attributes<'a>(reader: &mut Reader<'a>, pool: &Pool) -> Option<Attributes<'a>> {
    (0..reader.u2()?)
        .map(|_| {
            let name = pool.utf8(reader.u2()?)?.to_owned();
            let length = reader.u4()? as usize;
            Some((name, reader.take(length)?))
        })
        .collect()
}

/// Reads one field or method from its access flags, name, descriptor and attributes.
type ReadMember<'a, T> = fn(&Pool, u16, &str, &str, &Attributes<'a>) -> Option<T>;

fn members<'a, T>(reader: &mut Reader<'a>, pool: &Pool, read_one: ReadMember<'a, T>) -> Option<Vec<T>> {
    let mut found = Vec::new();
    for _ in 0..reader.u2()? {
        let access = reader.u2()?;
        let name = pool.utf8(reader.u2()?)?.to_owned();
        let descriptor = pool.utf8(reader.u2()?)?.to_owned();
        let attributes = attributes(reader, pool)?;
        found.extend(read_one(pool, access, &name, &descriptor, &attributes));
    }
    Some(found)
}

fn attribute<'a>(attributes: &Attributes<'a>, name: &str) -> Option<&'a [u8]> {
    attributes.iter().find(|(each, _)| each == name).map(|(_, data)| *data)
}

fn signature_of(pool: &Pool, attributes: &Attributes<'_>) -> Option<String> {
    let data = attribute(attributes, "Signature")?;
    pool.utf8(u16::from_be_bytes([*data.first()?, *data.get(1)?])).map(str::to_owned)
}

fn field(pool: &Pool, access: u16, name: &str, descriptor: &str, attrs: &Attributes<'_>) -> Option<JvmField> {
    let written = signature_of(pool, attrs).unwrap_or_else(|| descriptor.to_owned());
    let constant = attribute(attrs, "ConstantValue")
        .and_then(|data| pool.constant(u16::from_be_bytes([*data.first()?, *data.get(1)?]), descriptor));
    Some(JvmField {
        name: name.to_owned(),
        access,
        ty: Signature::new(&written).ty()?,
        constant,
        annotations: annotations_of(pool, attribute(attrs, "RuntimeVisibleAnnotations"), &mut AnnotationValues::new()),
    })
}

fn method(pool: &Pool, access: u16, name: &str, descriptor: &str, attrs: &Attributes<'_>) -> Option<JvmMethod> {
    let written = signature_of(pool, attrs);
    let mut signature = Signature::new(written.as_deref().unwrap_or(descriptor));
    let type_params = signature.type_params();
    let (params, returns, mut thrown) = signature.method()?;
    if thrown.is_empty() {
        thrown = thrown_of(pool, attribute(attrs, "Exceptions"));
    }
    let mut annotation_values = AnnotationValues::new();
    let annotations = annotations_of(pool, attribute(attrs, "RuntimeVisibleAnnotations"), &mut annotation_values);
    let (param_annotations, compatible_with) = parameter_annotations(pool, attribute(attrs, "RuntimeVisibleParameterAnnotations"));
    let param_names = parameter_names(pool, attribute(attrs, "MethodParameters"), params.len());
    Some(JvmMethod { hands_out_own: false, name: name.to_owned(), access, type_params, params, returns, thrown, annotations, param_annotations, compatible_with, annotation_values, param_names, equals: None })
}

/// A method with the instructions of its `Code` attribute, when it has one.
fn method_with_code<'a>(pool: &Pool, access: u16, name: &str, descriptor: &str, attrs: &Attributes<'a>) -> Option<(JvmMethod, Option<&'a [u8]>)> {
    let code = attribute(attrs, "Code").and_then(instructions_of);
    Some((method(pool, access, name, descriptor, attrs)?, code))
}

/// The instructions a `Code` attribute holds after its stack and local sizes and its length.
fn instructions_of(data: &[u8]) -> Option<&[u8]> {
    let mut reader = Reader { bytes: data, at: 0 };
    reader.take(U4_BYTES)?;
    let length = reader.u4()? as usize;
    reader.take(length)
}

/// Fills what the body of the class's `equals(Object)` does.
fn read_equals(class: &mut JvmClass, bodies: &[Option<&[u8]>], pool: &Pool) {
    let Some(at) = class.methods.iter().position(JvmMethod::is_object_equals) else { return };
    let Some(Some(code)) = bodies.get(at) else { return };
    let mut owners: Vec<&str> = class.supertypes().into_iter().map(JType::erased_name).collect();
    owners.push(&class.name);
    let accessor = |wanted: &str| class.methods.iter().position(|m| m.name == wanted && m.params.is_empty()).and_then(|at| bodies.get(at).copied().flatten());
    let summary = bytecode::equals_summary(code, &owners, &|index| pool.method_ref(index), &accessor);
    class.methods[at].equals = summary;
}

/// The parameter names a class compiled with `-parameters` carries; empty when it has none, or when
/// the entries do not match the signature (a synthetic parameter, or a name left out).
fn parameter_names(pool: &Pool, data: Option<&[u8]>, count: usize) -> Vec<String> {
    let Some(data) = data else { return Vec::new() };
    let mut reader = Reader { bytes: data, at: 0 };
    let written = usize::from(reader.u1().unwrap_or(0));
    let names: Option<Vec<String>> = (0..written)
        .map(|_| {
            let index = reader.u2()?;
            reader.u2()?;
            pool.utf8(index).map(str::to_owned)
        })
        .collect();
    names.filter(|names| names.len() == count).unwrap_or_default()
}

fn thrown_of(pool: &Pool, data: Option<&[u8]>) -> Vec<JType> {
    let Some(data) = data else { return Vec::new() };
    let mut reader = Reader { bytes: data, at: 0 };
    let count = reader.u2().unwrap_or(0);
    (0..count)
        .filter_map(|_| reader.u2().and_then(|i| pool.class_name(i)))
        .map(|name| JType::class(&name))
        .collect()
}

fn apply(class: &mut JvmClass, attributes: &Attributes<'_>, pool: &Pool) {
    if let Some(written) = signature_of(pool, attributes) {
        let mut signature = Signature::new(&written);
        class.type_params = signature.type_params();
        class.superclass = signature.ty().filter(|_| class.superclass.is_some());
        class.interfaces = std::iter::from_fn(|| signature.ty()).collect();
    }
    class.annotations = annotations_of(pool, attribute(attributes, "RuntimeVisibleAnnotations"), &mut class.annotation_values);
    class.sealed = attribute(attributes, "PermittedSubclasses").is_some();
    if let Some(data) = attribute(attributes, "InnerClasses") {
        class.member_classes = member_classes(pool, data, &class.name);
    }
}

fn member_classes(pool: &Pool, data: &[u8], owner: &str) -> Vec<String> {
    let mut reader = Reader { bytes: data, at: 0 };
    let count = reader.u2().unwrap_or(0);
    let mut found = Vec::new();
    for _ in 0..count {
        let (Some(inner), Some(outer), Some(_), Some(_)) = (reader.u2(), reader.u2(), reader.u2(), reader.u2()) else {
            break;
        };
        if pool.class_name(outer).as_deref() == Some(owner) {
            found.extend(pool.class_name(inner));
        }
    }
    found
}

fn annotations_of(pool: &Pool, data: Option<&[u8]>, values: &mut AnnotationValues) -> Vec<String> {
    let Some(data) = data else { return Vec::new() };
    let mut reader = Reader { bytes: data, at: 0 };
    annotation_list(pool, &mut reader, values).unwrap_or_default()
}

fn annotation_list(pool: &Pool, reader: &mut Reader<'_>, values: &mut AnnotationValues) -> Option<Vec<String>> {
    (0..reader.u2()?).map(|_| annotation(pool, reader, values)).collect()
}

/// An annotation's qualified name; its element values go into `values` by `<name>#<element>`.
fn annotation(pool: &Pool, reader: &mut Reader<'_>, values: &mut AnnotationValues) -> Option<String> {
    let descriptor = pool.utf8(reader.u2()?)?;
    let name = class_of(descriptor);
    for _ in 0..reader.u2()? {
        let element = pool.utf8(reader.u2()?)?;
        let mut found = Vec::new();
        element_value(pool, reader, &mut found, values)?;
        values.entry(format!("{name}#{element}")).or_default().extend(found);
    }
    Some(name)
}

/// The class a descriptor (`Lp/C;`) names, or the descriptor itself for a primitive or array.
fn class_of(descriptor: &str) -> String {
    descriptor.strip_prefix('L').and_then(|rest| rest.strip_suffix(';')).unwrap_or(descriptor).replace('/', ".")
}

/// Reads an element value: constants, class names and enum constant names go into `into`, a nested
/// annotation puts its own values into `values`.
fn element_value(pool: &Pool, reader: &mut Reader<'_>, into: &mut Vec<String>, values: &mut AnnotationValues) -> Option<()> {
    match reader.u1()? {
        b's' => into.push(pool.utf8(reader.u2()?)?.to_owned()),
        b'c' => into.push(class_of(pool.utf8(reader.u2()?)?)),
        b'e' => {
            reader.u2()?;
            into.push(pool.utf8(reader.u2()?)?.to_owned());
        }
        b'@' => {
            annotation(pool, reader, values)?;
        }
        b'[' => (0..reader.u2()?).try_for_each(|_| element_value(pool, reader, into, values))?,
        b'Z' => into.push((pool.number(reader.u2()?)? != "0").to_string()),
        _ => into.push(pool.number(reader.u2()?)?),
    }
    Some(())
}

/// The annotations of each parameter and its `@CompatibleWith` value, empty text for none.
fn parameter_annotations(pool: &Pool, data: Option<&[u8]>) -> (Vec<Vec<String>>, Vec<String>) {
    let Some(data) = data else { return (Vec::new(), Vec::new()) };
    let mut reader = Reader { bytes: data, at: 0 };
    let count = reader.u1().unwrap_or(0);
    (0..count)
        .map(|_| {
            let mut values = AnnotationValues::new();
            let names = annotation_list(pool, &mut reader, &mut values).unwrap_or_default();
            let compatible = values.remove(&format!("{COMPATIBLE_WITH}#value")).and_then(|found| found.into_iter().next());
            (names, compatible.unwrap_or_default())
        })
        .unzip()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pool() -> Pool {
        Pool(vec![Entry::Other, Entry::Utf8("low".to_owned()), Entry::Utf8("high".to_owned())])
    }

    #[test]
    fn the_method_parameters_attribute_gives_the_names_in_order() {
        let data = [2, 0, 1, 0, 0, 0, 2, 0, 0];
        assert_eq!(parameter_names(&pool(), Some(&data), 2), ["low", "high"]);
    }

    #[test]
    fn a_class_without_names_or_with_a_different_count_gives_none() {
        assert!(parameter_names(&pool(), None, 2).is_empty());
        assert!(parameter_names(&pool(), Some(&[1, 0, 1, 0, 0]), 2).is_empty());
        assert!(parameter_names(&pool(), Some(&[1, 0, 0, 0, 0]), 1).is_empty(), "a parameter without a name");
    }
}
