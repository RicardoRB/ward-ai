//! The body of the entry of what one file declares, in the forms of `body`: each chain of
//! namespace levels once, named by its place where a part uses it. The file of a part is not
//! written: the join sets it from the path of the unit. Anything that does not decode exactly is
//! no entry.

use super::filters::Filters;
use super::body::{Reader, Writer};
use super::expr::{Head, Segment, TypeExpr};
use super::model::{Const, Conversion, Level, Member, MemberKind, Param, Part, Using};
use super::read::{FileDeclarations, FileType};
use super::usage::Usage;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use ward_analysis_api::domain::types::{ParameterModifier, TypeKind};

const TYPE_KINDS: [TypeKind; 7] = [TypeKind::Class, TypeKind::Interface, TypeKind::Enum, TypeKind::Record, TypeKind::Annotation, TypeKind::Struct, TypeKind::Delegate];
const MEMBER_KINDS: [MemberKind; 4] = [MemberKind::Method, MemberKind::Constructor, MemberKind::Field, MemberKind::Property];
const MODIFIERS: [ParameterModifier; 4] = [ParameterModifier::Ref, ParameterModifier::Out, ParameterModifier::In, ParameterModifier::Params];
const OPERATORS: [char; 3] = ['+', '-', '*'];

// What is written before a `using`, a head of a type and a constant to say which form it is.
const USING_NAMESPACE: usize = 0;
const USING_STATIC: usize = 1;
const USING_ALIAS: usize = 2;
const HEAD_KEYWORD: usize = 0;
const HEAD_PATH: usize = 1;
const HEAD_TUPLE: usize = 2;
const CONST_TEXT: usize = 0;
const CONST_BOOL: usize = 1;
const CONST_LONG: usize = 2;
const CONST_DOUBLE: usize = 3;
const CONST_NAME: usize = 4;
const CONST_PATH: usize = 5;
const CONST_OP: usize = 6;
const CONST_NEG: usize = 7;

/// The place of each chain of levels of a file, in the order of their first use.
type Places = BTreeMap<*const Level, usize>;

/// The body of the entry of `file`; none when it holds something that would not be read back.
pub(super) fn encode(file: &FileDeclarations) -> Option<String> {
    let FileDeclarations { types, namespaces, global_usings, usage, attributes, antiforgery } = file;
    let mut chains: Vec<&Arc<[Level]>> = Vec::new();
    let mut places = Places::new();
    for found in types {
        places.entry(Arc::as_ptr(&found.part.levels).cast::<Level>()).or_insert_with(|| {
            chains.push(&found.part.levels);
            chains.len() - 1
        });
    }
    let mut out = Writer::default();
    out.list(&chains, |out, chain| out.list(chain.iter(), write_level));
    out.list(types, |out, found| write_type(out, found, &places));
    out.strings(namespaces);
    out.list(global_usings, write_using);
    write_usage(&mut out, usage);
    out.strings(attributes);
    for said in [antiforgery.adds, antiforgery.removes, antiforgery.hosts > 0, antiforgery.hosts > 1] {
        out.flag(said);
    }
    out.finish()
}

/// The declarations in `body`; none when `body` is not exactly those of one file.
pub(super) fn decode(body: &str) -> Option<FileDeclarations> {
    let mut input = Reader::new(body);
    let chains: Vec<Arc<[Level]>> = input.list(|input| input.list::<_, Vec<Level>>(read_level).map(Arc::from))?;
    let types = input.list(|input| read_type(input, &chains))?;
    let namespaces = input.list(Reader::string)?;
    let global_usings = input.list(read_using)?;
    let usage = read_usage(&mut input)?;
    let attributes = input.list(Reader::string)?;
    let antiforgery = Filters { adds: input.flag()?, removes: input.flag()?, hosts: usize::from(input.flag()?) + usize::from(input.flag()?) };
    input.is_done().then_some(FileDeclarations { types, namespaces, global_usings, usage, attributes, antiforgery })
}

fn write_level(out: &mut Writer, level: &Level) {
    let Level { namespace, usings } = level;
    out.string(namespace);
    out.list(usings, write_using);
}

fn read_level(input: &mut Reader<'_>) -> Option<Level> {
    let namespace = input.string()?;
    let usings = input.list(read_using)?;
    Some(Level { namespace, usings })
}

fn write_using(out: &mut Writer, using: &Using) {
    match using {
        Using::Namespace(name) => {
            out.number(USING_NAMESPACE);
            out.string(name);
        }
        Using::Static(name) => {
            out.number(USING_STATIC);
            out.string(name);
        }
        Using::Alias(name, target) => {
            out.number(USING_ALIAS);
            out.string(name);
            out.option(target.as_ref(), write_type_expr);
        }
    }
}

fn read_using(input: &mut Reader<'_>) -> Option<Using> {
    match input.number()? {
        USING_NAMESPACE => input.string().map(Using::Namespace),
        USING_STATIC => input.string().map(Using::Static),
        USING_ALIAS => Some(Using::Alias(input.string()?, input.option(read_type_expr).ok()?)),
        _ => None,
    }
}

fn write_type_expr(out: &mut Writer, written: &TypeExpr) {
    let TypeExpr { head, nullable, arrays } = written;
    out.flag(*nullable);
    out.number(arrays);
    out.nested(|out| write_head(out, head));
}

fn read_type_expr(input: &mut Reader<'_>) -> Option<TypeExpr> {
    let nullable = input.flag()?;
    let arrays = input.number()?;
    let head = input.nested(read_head)?;
    Some(TypeExpr { head, nullable, arrays })
}

fn write_head(out: &mut Writer, head: &Head) {
    match head {
        Head::Keyword(system, primitive) => {
            out.number(HEAD_KEYWORD);
            out.string(system);
            out.flag(*primitive);
        }
        Head::Path(segments) => {
            out.number(HEAD_PATH);
            out.list(segments, write_segment);
        }
        Head::Tuple(elements) => {
            out.number(HEAD_TUPLE);
            out.list(elements, |out, (name, element)| {
                out.string(name);
                write_type_expr(out, element);
            });
        }
    }
}

fn read_head(input: &mut Reader<'_>) -> Option<Head> {
    match input.number()? {
        HEAD_KEYWORD => {
            let system = input.string()?;
            Head::keyword(&system, input.flag()?)
        }
        HEAD_PATH => input.list(read_segment).map(Head::Path),
        HEAD_TUPLE => input.list(|input| Some((input.string()?, read_type_expr(input)?))).map(Head::Tuple),
        _ => None,
    }
}

fn write_segment(out: &mut Writer, segment: &Segment) {
    let Segment { name, args } = segment;
    out.string(name);
    out.list(args, write_type_expr);
}

fn read_segment(input: &mut Reader<'_>) -> Option<Segment> {
    let name = input.string()?;
    let args = input.list(read_type_expr)?;
    Some(Segment { name, args })
}

fn write_const(out: &mut Writer, value: &Const) {
    out.nested(|out| write_const_form(out, value));
}

fn read_const(input: &mut Reader<'_>) -> Option<Const> {
    input.nested(read_const_form)
}

fn write_const_form(out: &mut Writer, value: &Const) {
    match value {
        Const::Text(text) => {
            out.number(CONST_TEXT);
            out.string(text);
        }
        Const::Bool(flag) => {
            out.number(CONST_BOOL);
            out.flag(*flag);
        }
        Const::Long(number) => {
            out.number(CONST_LONG);
            out.number(number);
        }
        Const::Double(bits) => {
            out.number(CONST_DOUBLE);
            out.number(bits);
        }
        Const::Name(name) => {
            out.number(CONST_NAME);
            out.string(name);
        }
        Const::Path(names) => {
            out.number(CONST_PATH);
            out.strings(names);
        }
        Const::Op(op, left, right) => {
            out.number(CONST_OP);
            out.one_of(&OPERATORS, op);
            write_const(out, left);
            write_const(out, right);
        }
        Const::Neg(operand) => {
            out.number(CONST_NEG);
            write_const(out, operand);
        }
    }
}

fn read_const_form(input: &mut Reader<'_>) -> Option<Const> {
    match input.number()? {
        CONST_TEXT => input.string().map(Const::Text),
        CONST_BOOL => input.flag().map(Const::Bool),
        CONST_LONG => input.integer().map(Const::Long),
        CONST_DOUBLE => input.integer().map(Const::Double),
        CONST_NAME => input.string().map(Const::Name),
        CONST_PATH => input.list(Reader::string).map(Const::Path),
        CONST_OP => Some(Const::Op(input.one_of(&OPERATORS)?, Box::new(read_const(input)?), Box::new(read_const(input)?))),
        CONST_NEG => Some(Const::Neg(Box::new(read_const(input)?))),
        _ => None,
    }
}

fn write_param(out: &mut Writer, param: &Param) {
    let Param { name, ty, modifier, is_this, optional, attributes } = param;
    out.string(name);
    out.option(ty.as_ref(), write_type_expr);
    out.option(modifier.as_ref(), |out, modifier| out.one_of(&MODIFIERS, modifier));
    out.flag(*is_this);
    out.flag(*optional);
    out.strings(attributes);
}

fn read_param(input: &mut Reader<'_>) -> Option<Param> {
    let name = input.string()?;
    let ty = input.option(read_type_expr).ok()?;
    let modifier = input.option(|input| input.one_of(&MODIFIERS)).ok()?;
    let is_this = input.flag()?;
    let optional = input.flag()?;
    let attributes = input.list(Reader::string)?;
    Some(Param { name, ty, modifier, is_this, optional, attributes })
}

fn write_member(out: &mut Writer, member: &Member) {
    let Member { kind, name, mods, ty, params, type_params, attributes, bodyless, value } = member;
    out.one_of(&MEMBER_KINDS, kind);
    out.string(name);
    out.strings(mods);
    out.option(ty.as_ref(), write_type_expr);
    out.list(params, write_param);
    out.strings(type_params);
    out.strings(attributes);
    out.flag(*bodyless);
    out.option(value.as_ref(), write_const);
}

fn read_member(input: &mut Reader<'_>) -> Option<Member> {
    let kind = input.one_of(&MEMBER_KINDS)?;
    let name = input.string()?;
    let mods = input.list(Reader::string)?;
    let ty = input.option(read_type_expr).ok()?;
    let params = input.list(read_param)?;
    let type_params = input.list(Reader::string)?;
    let attributes = input.list(Reader::string)?;
    let bodyless = input.flag()?;
    let value = input.option(read_const).ok()?;
    Some(Member { kind, name, mods, ty, params, type_params, attributes, bodyless, value })
}

fn write_conversion(out: &mut Writer, conversion: &Conversion) {
    let Conversion { explicit, from, to } = conversion;
    out.flag(*explicit);
    out.option(from.as_ref(), write_type_expr);
    out.option(to.as_ref(), write_type_expr);
}

fn read_conversion(input: &mut Reader<'_>) -> Option<Conversion> {
    let explicit = input.flag()?;
    let from = input.option(read_type_expr).ok()?;
    let to = input.option(read_type_expr).ok()?;
    Some(Conversion { explicit, from, to })
}

fn write_type(out: &mut Writer, found: &FileType, places: &Places) {
    let FileType { key, name, arity, kind, mods, part, start } = found;
    out.string(key);
    out.string(name);
    out.number(arity);
    out.one_of(&TYPE_KINDS, kind);
    out.strings(mods);
    out.number(start);
    write_part(out, part, places);
}

fn read_type(input: &mut Reader<'_>, chains: &[Arc<[Level]>]) -> Option<FileType> {
    let key = input.string()?;
    let name = input.string()?;
    let arity = input.number()?;
    let kind = input.one_of(&TYPE_KINDS)?;
    let mods = input.list(Reader::string)?;
    let start = input.number()?;
    let part = read_part(input, chains)?;
    Some(FileType { key, name, arity, kind, mods, part, start })
}

fn write_part(out: &mut Writer, part: &Part, places: &Places) {
    let Part { file, levels, outer, type_params, bases, members, attributes, primary, converts, conversions, equates } = part;
    // A part that names a file would not be read back: the join names it.
    out.require(file.is_empty());
    let place = places.get(&Arc::as_ptr(levels).cast::<Level>());
    out.require(place.is_some());
    out.number(place.copied().unwrap_or_default());
    out.strings(outer);
    out.strings(type_params);
    out.list(bases, |out, base| out.option(base.as_ref(), write_type_expr));
    out.list(members, write_member);
    out.strings(attributes);
    out.strings(primary);
    out.flag(*converts);
    out.list(conversions, write_conversion);
    out.flag(*equates);
}

fn read_part(input: &mut Reader<'_>, chains: &[Arc<[Level]>]) -> Option<Part> {
    let levels = Arc::clone(chains.get(input.number()?)?);
    let outer = input.list(Reader::string)?;
    let type_params = input.list(Reader::string)?;
    let bases = input.list(|input| input.option(read_type_expr).ok())?;
    let members = input.list(read_member)?;
    let attributes = input.list(Reader::string)?;
    let primary = input.list(Reader::string)?;
    let converts = input.flag()?;
    let conversions = input.list(read_conversion)?;
    let equates = input.flag()?;
    Some(Part { file: String::new(), levels, outer, type_params, bases, members, attributes, primary, converts, conversions, equates })
}

fn write_usage(out: &mut Writer, usage: &Usage) {
    let Usage { constructed, open_new, mentioned, internals_visible } = usage;
    out.strings(constructed);
    out.flag(*open_new);
    out.strings(mentioned);
    out.flag(*internals_visible);
}

fn read_usage(input: &mut Reader<'_>) -> Option<Usage> {
    let constructed: BTreeSet<String> = input.list(Reader::string)?;
    let open_new = input.flag()?;
    let mentioned = input.list(Reader::string)?;
    let internals_visible = input.flag()?;
    Some(Usage { constructed, open_new, mentioned, internals_visible })
}

#[cfg(test)]
mod tests {
    use super::super::body::MAX_DEPTH;
    use super::*;

    fn strings<C: FromIterator<String>>(items: &[&str]) -> C {
        items.iter().map(|item| (*item).to_owned()).collect()
    }

    fn path(name: &str, args: Vec<TypeExpr>) -> TypeExpr {
        TypeExpr { head: Head::Path(vec![Segment { name: name.to_owned(), args }]), nullable: true, arrays: 2 }
    }

    fn constants() -> Vec<Const> {
        let forms = [Const::Text("a;1 naïve".to_owned()), Const::Bool(true), Const::Long(i64::MIN), Const::Double(u64::MAX), Const::Name("N".to_owned()), Const::Path(strings(&["A", "B"]))];
        let operators = OPERATORS.map(|op| Const::Op(op, Box::new(Const::Long(1)), Box::new(Const::Neg(Box::new(Const::Long(-2))))));
        forms.into_iter().chain(operators).collect()
    }

    fn members() -> Vec<Member> {
        let tuple = TypeExpr { head: Head::Tuple(vec![("a".to_owned(), path("T", Vec::new())), (String::new(), path("List", vec![path("U", Vec::new())]))]), nullable: false, arrays: 0 };
        let param = |modifier| Param { name: "p".to_owned(), ty: Head::keyword("System.Int32", true).map(|head| TypeExpr { head, nullable: false, arrays: 0 }), modifier, is_this: true, optional: true, attributes: strings(&["NotNull"]) };
        let params: Vec<Param> = MODIFIERS.map(Some).into_iter().chain([None]).map(param).collect();
        let member = |kind, value| Member { kind, name: "m".to_owned(), mods: strings(&["public", "static"]), ty: Some(tuple.clone()), params: params.clone(), type_params: strings(&["T"]), attributes: strings(&["Obsolete"]), bodyless: true, value };
        let plain = Member { kind: MemberKind::Field, name: String::new(), mods: BTreeSet::new(), ty: None, params: Vec::new(), type_params: Vec::new(), attributes: Vec::new(), bodyless: false, value: None };
        constants().into_iter().zip(MEMBER_KINDS.into_iter().cycle()).map(|(value, kind)| member(kind, Some(value))).chain([plain]).collect()
    }

    fn declarations() -> FileDeclarations {
        let usings = vec![Using::Namespace("System".to_owned()), Using::Static("System.Math".to_owned()), Using::Alias("L".to_owned(), Some(path("List", Vec::new()))), Using::Alias("M".to_owned(), None)];
        let outermost = Level { namespace: String::new(), usings: usings.clone() };
        let shared: Arc<[Level]> = Arc::from([outermost.clone()]);
        let inner: Arc<[Level]> = Arc::from([outermost, Level { namespace: "Shop".to_owned(), usings: Vec::new() }]);
        let part = |levels: &Arc<[Level]>| Part {
            file: String::new(),
            levels: Arc::clone(levels),
            outer: strings(&["Shop.A`0"]),
            type_params: strings(&["T"]),
            bases: vec![Some(path("Base", Vec::new())), None],
            members: members(),
            attributes: strings(&["Serializable"]),
            primary: strings(&["id"]),
            converts: true,
            equates: true,
            conversions: vec![Conversion { explicit: true, from: Some(path("A", Vec::new())), to: None }, Conversion { explicit: false, from: None, to: Some(path("B", Vec::new())) }],
        };
        let chains = [&shared, &inner, &shared];
        let types = TYPE_KINDS.into_iter().zip(chains.into_iter().cycle()).enumerate().map(|(at, (kind, levels))| FileType { key: format!("Shop.C{at}`1"), name: format!("Shop.C{at}"), arity: 1, kind, mods: strings(&["partial"]), part: part(levels), start: at * 10 }).collect();
        FileDeclarations {
            types,
            namespaces: strings(&["Shop"]),
            global_usings: usings,
            usage: Usage { constructed: strings(&["A"]), open_new: true, mentioned: strings(&["B"]), internals_visible: true },
            attributes: strings(&["ComVisible"]),
            antiforgery: Filters { adds: true, hosts: 1, ..Filters::default() },
        }
    }

    #[test]
    fn declarations_with_every_form_are_read_back_and_parts_share_their_chains_again() {
        for file in [declarations(), FileDeclarations::default()] {
            let body = encode(&file).expect("encoded");
            assert_eq!(decode(&body), Some(file));
        }
        let read = encode(&declarations()).and_then(|body| decode(&body)).expect("decoded");
        assert!(Arc::ptr_eq(&read.types[0].part.levels, &read.types[2].part.levels));
        assert!(!Arc::ptr_eq(&read.types[0].part.levels, &read.types[1].part.levels));
    }

    #[test]
    fn a_cut_body_and_a_body_with_more_after_it_are_no_entry() {
        // One type holds every form of a member and of a part, and each cut decodes what is before it.
        let mut file = declarations();
        file.types.truncate(1);
        let body = encode(&file).expect("encoded");
        for (at, _) in body.char_indices() {
            assert_eq!(decode(&body[..at]), None, "cut at {at}");
        }
        assert_eq!(decode(&format!("{body}0;")), None);
    }

    /// A body with no type whose only part is one global alias of the type `written`.
    fn alias_of(written: &str) -> String {
        format!("0;0;0;1;2;1;a1;{written}0;0;0;0;0;0;0;0;0;")
    }

    #[test]
    fn a_body_that_is_not_exactly_declarations_is_no_entry() {
        assert!(decode("0;0;0;0;0;0;0;0;0;0;0;0;0;").is_some());
        assert!(decode(&alias_of("0;0;1;0;")).is_some());
        let bad = [
            // A count and a length beyond the text, numbers that are not digits, a length inside a character.
            "99999999999999999;",
            "0;0;1;999999999999;a",
            "+0;0;0;0;0;0;0;0;0;0;",
            ";0;0;0;0;0;0;0;0;0;",
            "0;0;1;1;é0;0;0;0;0;0;0;",
            // A flag that is neither 0 nor 1, an unknown using, a chain that is not there.
            "0;0;0;0;0;2;0;0;0;0;",
            "0;0;0;1;7;0;0;0;0;0;0;0;",
            "0;1;1;a1;a0;0;0;0;5;0;0;0;0;0;0;0;0;0;0;0;0;0;0;0;",
        ];
        for body in bad {
            assert_eq!(decode(body), None, "{body}");
        }
        // An unknown head, a keyword that names no type, a primitive flag that does not fit it.
        for written in ["0;0;9;", "0;0;0;3;Foo1;", "0;0;0;12;System.Int320;"] {
            assert_eq!(decode(&alias_of(written)), None, "{written}");
        }
    }

    fn negated(times: usize) -> FileDeclarations {
        let value = (0..times).fold(Const::Long(1), |operand, _| Const::Neg(Box::new(operand)));
        let mut file = declarations();
        file.types[0].part.members[0].value = Some(value);
        file
    }

    #[test]
    fn what_nests_deeper_than_the_reader_follows_is_not_written() {
        let deepest = negated(MAX_DEPTH - 1);
        assert_eq!(encode(&deepest).and_then(|body| decode(&body)), Some(deepest));
        assert_eq!(encode(&negated(MAX_DEPTH)), None);
        let generic = (0..MAX_DEPTH).fold(path("T", Vec::new()), |inner, _| path("List", vec![inner]));
        let mut file = declarations();
        file.global_usings.push(Using::Alias("D".to_owned(), Some(generic)));
        assert_eq!(encode(&file), None);
        let unbounded = format!("{}0;0;1;0;", "0;0;1;1;1;a1;".repeat(MAX_DEPTH));
        assert_eq!(decode(&alias_of(&unbounded)), None, "deeper than the bound");
    }
}
