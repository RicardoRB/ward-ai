//! The literal tokens of the Kotlin lexer and the number rules, which need more than one literal.

use super::token::T;

/// Every token of the default and `Inside` modes that is one literal text.
pub(super) const CODE_LITERALS: &[(&str, T)] = &[
    ("...", T::Reserved),
    (".", T::Dot),
    (",", T::Comma),
    ("(", T::Lparen),
    ("[", T::Lsquare),
    ("{", T::Lcurl),
    ("}", T::Rcurl),
    ("*", T::Mult),
    ("%", T::Mod),
    ("/", T::Div),
    ("+", T::Add),
    ("-", T::Sub),
    ("++", T::Incr),
    ("--", T::Decr),
    ("&&", T::Conj),
    ("&", T::Amp),
    ("||", T::Disj),
    ("!", T::Excl),
    (":", T::Colon),
    (";", T::Semicolon),
    ("=", T::Assignment),
    ("+=", T::AddAssignment),
    ("-=", T::SubAssignment),
    ("*=", T::MultAssignment),
    ("/=", T::DivAssignment),
    ("%=", T::ModAssignment),
    ("->", T::Arrow),
    ("=>", T::DoubleArrow),
    ("..<", T::RangeUntil),
    ("..", T::Range),
    ("::", T::Coloncolon),
    ("?::", T::QColoncolon),
    (";;", T::DoubleSemicolon),
    ("#", T::Hash),
    ("@", T::At),
    ("?", T::Quest),
    ("?:", T::Elvis),
    ("<", T::Langle),
    (">", T::Rangle),
    ("<=", T::Le),
    (">=", T::Ge),
    ("!=", T::ExclEq),
    ("!==", T::ExclEqeq),
    ("as?", T::AsSafe),
    ("==", T::Eqeq),
    ("===", T::Eqeqeq),
    ("'", T::SingleQuote),
    ("@file", T::FileSite),
    ("package", T::Package),
    ("import", T::Import),
    ("class", T::Class),
    ("interface", T::Interface),
    ("context", T::Context),
    ("value", T::Value),
    ("expect", T::Expect),
    ("actual", T::Actual),
    ("fun", T::Fun),
    ("object", T::Object),
    ("val", T::Val),
    ("var", T::Var),
    ("typealias", T::TypeAlias),
    ("constructor", T::Constructor),
    ("by", T::By),
    ("companion", T::Companion),
    ("init", T::Init),
    ("this", T::This),
    ("super", T::Super),
    ("typeof", T::Typeof),
    ("where", T::Where),
    ("if", T::If),
    ("else", T::Else),
    ("when", T::When),
    ("try", T::Try),
    ("catch", T::Catch),
    ("finally", T::Finally),
    ("for", T::For),
    ("do", T::Do),
    ("while", T::While),
    ("throw", T::Throw),
    ("return", T::Return),
    ("continue", T::Continue),
    ("break", T::Break),
    ("as", T::As),
    ("is", T::Is),
    ("in", T::In),
    ("out", T::Out),
    ("@field", T::FieldSite),
    ("field", T::Field),
    ("@property", T::PropertySite),
    ("@get", T::GetSite),
    ("@set", T::SetSite),
    ("get", T::Getter),
    ("set", T::Setter),
    ("@receiver", T::ReceiverSite),
    ("@param", T::ParamSite),
    ("@setparam", T::SetparamSite),
    ("@delegate", T::DelegateSite),
    ("dynamic", T::Dynamic),
    ("public", T::Public),
    ("private", T::Private),
    ("protected", T::Protected),
    ("internal", T::Internal),
    ("enum", T::Enum),
    ("sealed", T::Sealed),
    ("annotation", T::Annotation),
    ("data", T::Data),
    ("inner", T::Inner),
    ("tailrec", T::Tailrec),
    ("operator", T::Operator),
    ("inline", T::Inline),
    ("infix", T::Infix),
    ("external", T::External),
    ("suspend", T::Suspend),
    ("override", T::Override),
    ("abstract", T::Abstract),
    ("final", T::Final),
    ("open", T::Open),
    ("const", T::Const),
    ("lateinit", T::Lateinit),
    ("vararg", T::Vararg),
    ("noinline", T::Noinline),
    ("crossinline", T::Crossinline),
    ("reified", T::Reified),
    ("null", T::NullLiteral),
    ("true", T::BooleanLiteral),
    ("false", T::BooleanLiteral),
    (")", T::Rparen),
    ("]", T::Rsquare),
];

/// The number of code points of `text`.
pub(super) fn code_point_len(text: &str) -> usize {
    text.chars().count()
}

/// `UNICODE_CLASS_ND`: a decimal digit.
pub(super) fn is_digit(c: char) -> bool {
    c.is_ascii_digit() || (!c.is_ascii() && c.is_numeric())
}

/// `Letter`: a letter of the classes Lu, Ll, Lt, Lm, Lo or Nl.
pub(super) fn is_letter(c: char) -> bool {
    c.is_alphabetic()
}

fn nonzero(c: Option<&char>) -> bool {
    c.is_some_and(|&c| is_digit(c) && c != '0')
}

/// The end of the longest `D ((D | '_')* D)?` at `i`, if a digit starts there.
fn digit_run(cs: &[char], i: usize) -> Option<usize> {
    if !cs.get(i).is_some_and(|&c| is_digit(c)) {
        return None;
    }
    let mut end = i + 1;
    let mut j = i + 1;
    while let Some(&c) = cs.get(j) {
        if is_digit(c) {
            end = j + 1;
        } else if c != '_' {
            break;
        }
        j += 1;
    }
    Some(end)
}

/// The end of a whole `[D_]` run at `i` when it ends with a digit, else `None`.
fn exact_run(cs: &[char], i: usize) -> Option<usize> {
    let end = digit_run(cs, i)?;
    let next = cs.get(end);
    (next != Some(&'_') && !next.is_some_and(|&c| is_digit(c))).then_some(end)
}

/// `[eE] ('+' | '-')? D ((D | '_')* D)?` at `i`.
fn exponent(cs: &[char], i: usize) -> Option<usize> {
    if !matches!(cs.get(i), Some('e' | 'E')) {
        return None;
    }
    let sign = usize::from(matches!(cs.get(i + 1), Some('+' | '-')));
    digit_run(cs, i + 1 + sign)
}

fn integer(cs: &[char]) -> usize {
    if cs.first() == Some(&'0') {
        return 1;
    }
    if !nonzero(cs.first()) {
        return 0;
    }
    let mantissa = digit_run(cs, 0).unwrap_or(1);
    match exact_run(cs, 0) {
        Some(end) => exponent(cs, end).unwrap_or(end),
        None => mantissa,
    }
}

fn double(cs: &[char]) -> usize {
    let dot = match cs.first() {
        Some('.') => Some(0),
        Some('0') if cs.get(1) == Some(&'.') => Some(1),
        _ if nonzero(cs.first()) => exact_run(cs, 0).filter(|&end| cs.get(end) == Some(&'.')),
        _ => None,
    };
    let Some(dot) = dot.filter(|&d| cs.get(d) == Some(&'.')) else {
        return 0;
    };
    let Some(fraction) = digit_run(cs, dot + 1) else {
        return 0;
    };
    match exact_run(cs, dot + 1) {
        Some(end) => exponent(cs, end).unwrap_or(end),
        None => fraction,
    }
}

/// The `0` and the letter that open a number of another radix.
const RADIX_PREFIX_LEN: usize = 2;

fn radix(cs: &[char], marks: [char; 2], digit: fn(char) -> bool) -> usize {
    if cs.first() != Some(&'0') || !cs.get(1).is_some_and(|c| marks.contains(c)) {
        return 0;
    }
    if !cs.get(RADIX_PREFIX_LEN).is_some_and(|&c| digit(c)) {
        return 0;
    }
    RADIX_PREFIX_LEN + cs[RADIX_PREFIX_LEN..]
        .iter()
        .take_while(|&&c| digit(c) || c == '_')
        .count()
}

fn suffixed(cs: &[char], len: usize, marks: [char; 2]) -> usize {
    if len > 0 && cs.get(len).is_some_and(|c| marks.contains(c)) {
        len + 1
    } else {
        0
    }
}

/// Offers every number rule that matches at the start of `cs`.
pub(super) fn number(cs: &[char], offer: &mut impl FnMut(T, usize)) {
    let int = integer(cs);
    let real = double(cs);
    offer(
        T::RealLiteral,
        real.max(suffixed(cs, real, ['f', 'F']))
            .max(suffixed(cs, int, ['f', 'F'])),
    );
    let hex = radix(cs, ['x', 'X'], |c| c.is_ascii_hexdigit());
    let bin = radix(cs, ['b', 'B'], |c| matches!(c, '0' | '1'));
    for base in [int, hex, bin] {
        offer(T::LongLiteral, suffixed(cs, base, ['L', 'L']));
        let unsigned = suffixed(cs, base, ['u', 'U']);
        offer(
            T::UnsignedLiteral,
            unsigned.max(suffixed(cs, unsigned, ['L', 'L'])),
        );
    }
    offer(T::IntegerLiteral, int);
    offer(T::HexLiteral, hex);
    offer(T::BinLiteral, bin);
}
