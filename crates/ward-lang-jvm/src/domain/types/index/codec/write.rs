//! Writes the body of a stored entry. Every struct is taken apart completely, so a new field does
//! not compile until it is written and read.
use super::super::entry::{FileEntry, PackageInfo, StoredClass};
use super::super::wire::{number_to, text_to};
use crate::domain::types::holds::{Arg, Summary, Value};
use crate::domain::types::jtype::JType;
use crate::domain::types::opaque::Declaration;
use crate::domain::types::model::{AnnotationValues, Arity, JvmClass, JvmField, JvmMethod, Kind, OnlyReturn, RawEquals, TypeParam, Unresolved};
use ward_analysis_api::domain::types::{ConstantValue, DeclaredCallable, DeclaredParameter};

/// The body of `entry`.
pub(super) fn body(entry: &FileEntry) -> String {
    let FileEntry { names, classes, declarations, package, callables, written, asked } = entry;
    let mut writer = Writer::default();
    writer.strings_of(names);
    writer.list(classes, Writer::stored);
    writer.list(declarations, declaration);
    writer.option(package.as_ref(), Writer::package);
    writer.list(callables, Writer::callable);
    writer.strings_of(written);
    writer.list(asked, |writer, (name, answer)| {
        writer.string(name);
        writer.flag(*answer);
    });
    writer.data
}

#[derive(Default)]
struct Writer {
    data: String,
}

// The values an entry is made of.
impl Writer {
    fn callable(&mut self, callable: &DeclaredCallable) {
        let DeclaredCallable { holder, name, extension, parameters } = callable;
        self.string(holder);
        self.string(name);
        self.flag(*extension);
        self.list(parameters, |writer, DeclaredParameter { name, vararg, default }| {
            writer.string(name);
            writer.flag(*vararg);
            writer.flag(*default);
        });
    }

    fn wide(&mut self, value: u64) {
        number_to(&mut self.data, value);
    }

    fn number(&mut self, value: usize) {
        self.wide(value as u64);
    }

    fn letter(&mut self, letter: char) {
        self.data.push(letter);
    }

    fn flag(&mut self, value: bool) {
        self.letter(if value { 'y' } else { 'n' });
    }

    fn string(&mut self, text: &str) {
        text_to(&mut self.data, text);
    }

    fn list<T>(&mut self, items: &[T], mut write: impl FnMut(&mut Self, &T)) {
        self.number(items.len());
        for item in items {
            write(self, item);
        }
    }

    fn option<T: ?Sized>(&mut self, value: Option<&T>, write: impl FnOnce(&mut Self, &T)) {
        self.flag(value.is_some());
        if let Some(value) = value {
            write(self, value);
        }
    }

    fn strings_of(&mut self, texts: &[String]) {
        self.list(texts, |writer, text| writer.string(text));
    }
}

fn declaration(writer: &mut Writer, declaration: &Declaration) {
    let Declaration { binary, parent, name, textual, unshadowed } = declaration;
    writer.string(binary);
    writer.string(parent);
    writer.string(name);
    writer.flag(*textual);
    writer.strings_of(unshadowed);
}

// The classes and their members.
impl Writer {
    fn package(&mut self, package: &PackageInfo) {
        let PackageInfo { name, annotations } = package;
        self.string(name);
        self.strings_of(annotations);
    }

    fn stored(&mut self, stored: &StoredClass) {
        let StoredClass { class, digest } = stored;
        self.class(class);
        self.string(digest);
    }

    fn class(&mut self, class: &JvmClass) {
        let JvmClass {
            name,
            kind,
            access,
            superclass,
            interfaces,
            type_params,
            fields,
            methods,
            unresolved,
            annotations,
            annotation_values,
            member_classes,
            sealed,
            unresolved_supertype,
        } = class;
        self.string(name);
        self.kind(*kind);
        self.number(usize::from(*access));
        self.option(superclass.as_ref(), Writer::ty);
        self.list(interfaces, Writer::ty);
        self.list(type_params, Writer::type_param);
        self.list(fields, Writer::field);
        self.list(methods, Writer::method);
        self.list(unresolved, write_unresolved);
        self.strings_of(annotations);
        self.values(annotation_values);
        self.strings_of(member_classes);
        self.flag(*sealed);
        self.flag(*unresolved_supertype);
    }

    fn kind(&mut self, kind: Kind) {
        self.letter(match kind {
            Kind::Class => 'c',
            Kind::Interface => 'i',
            Kind::Enum => 'e',
            Kind::Record => 'r',
            Kind::Annotation => 'a',
        });
    }

    fn values(&mut self, values: &AnnotationValues) {
        self.number(values.len());
        for (name, texts) in values {
            self.string(name);
            self.strings_of(texts);
        }
    }

    fn type_param(&mut self, param: &TypeParam) {
        let TypeParam { name, bounds } = param;
        self.string(name);
        self.list(bounds, Writer::ty);
    }

    fn field(&mut self, field: &JvmField) {
        let JvmField { name, access, ty, constant, annotations } = field;
        self.string(name);
        self.number(usize::from(*access));
        self.ty(ty);
        self.option(constant.as_ref(), Writer::constant);
        self.strings_of(annotations);
    }

    fn constant(&mut self, constant: &ConstantValue) {
        match constant {
            ConstantValue::Text(text) => {
                self.letter('s');
                self.string(text);
            }
            ConstantValue::Bool(value) => {
                self.letter('b');
                self.flag(*value);
            }
            ConstantValue::Long(value) => {
                self.letter('l');
                self.wide(u64::from_le_bytes(value.to_le_bytes()));
            }
            ConstantValue::Double(value) => {
                self.letter('d');
                self.wide(value.to_bits());
            }
        }
    }

    fn method(&mut self, method: &JvmMethod) {
        let JvmMethod {
            name,
            access,
            type_params,
            params,
            returns,
            thrown,
            annotations,
            param_annotations,
            compatible_with,
            annotation_values,
            param_names,
            equals,
            holds,
        } = method;
        self.string(name);
        self.number(usize::from(*access));
        self.list(type_params, Writer::type_param);
        self.list(params, Writer::ty);
        self.ty(returns);
        self.list(thrown, Writer::ty);
        self.strings_of(annotations);
        self.list(param_annotations, |writer, each| writer.strings_of(each));
        self.strings_of(compatible_with);
        self.values(annotation_values);
        self.strings_of(param_names);
        self.option(equals.as_ref(), Writer::equals);
        self.option(holds.as_deref(), Writer::summary);
    }

    fn equals(&mut self, equals: &RawEquals) {
        let RawEquals { only, compares_class, requires_super, accepts, accessors } = equals;
        self.option(only.as_ref(), |writer, only| {
            writer.letter(match only {
                OnlyReturn::Identity => 'i',
                OnlyReturn::AsksSuper => 's',
            });
        });
        self.flag(*compares_class);
        self.flag(*requires_super);
        self.strings_of(accepts);
        self.strings_of(accessors);
    }
}

// The types and what a body holds.
impl Writer {
    fn ty(&mut self, ty: &JType) {
        match ty {
            JType::Primitive(name) => {
                self.letter('p');
                self.string(name);
            }
            JType::Class { name, args } => {
                self.letter('c');
                self.string(name);
                self.list(args, Writer::ty);
            }
            JType::Array(component) => {
                self.letter('a');
                self.ty(component);
            }
            JType::Var(name) => {
                self.letter('v');
                self.string(name);
            }
            JType::Wildcard { bound, upper } => {
                self.letter('w');
                self.option(bound.as_deref(), Writer::ty);
                self.flag(*upper);
            }
        }
    }

    fn summary(&mut self, summary: &Summary) {
        match summary {
            Summary::Returns(values) => {
                self.letter('r');
                self.list(values, Writer::value);
            }
            Summary::Assigns(values) => {
                self.letter('a');
                self.list(values, Writer::value);
            }
        }
    }

    fn value(&mut self, value: &Value) {
        match value {
            Value::Parameter(at) => {
                self.letter('p');
                self.number(*at);
            }
            Value::Field => self.letter('f'),
            Value::New { class, args } => {
                self.letter('n');
                self.string(class);
                self.list(args, Writer::arg);
            }
            Value::Delegate { to_super, args } => {
                self.letter('d');
                self.flag(*to_super);
                self.list(args, Writer::arg);
            }
            Value::Call { name, args } => {
                self.letter('c');
                self.string(name);
                self.list(args, Writer::arg);
            }
            Value::Plain => self.letter('l'),
            Value::Unknown => self.letter('u'),
        }
    }

    fn arg(&mut self, arg: &Arg) {
        let Arg { value, ty } = arg;
        self.value(value);
        self.option(ty.as_ref(), Writer::ty);
    }
}

fn write_unresolved(writer: &mut Writer, method: &Unresolved) {
    let Unresolved { name, arity: Arity { least, most } } = method;
    writer.string(name);
    writer.number(*least);
    writer.option(most.as_ref(), |each, count| each.number(*count));
}
