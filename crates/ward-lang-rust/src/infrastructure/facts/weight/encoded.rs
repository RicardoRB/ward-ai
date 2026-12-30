//! The form in which the read of a file is kept between runs: compact JSON, beside the rest of the
//! read of its declarations.
use super::{Body, Call, Piece, Texts, Weight};
use serde_json::{Value, json};

impl Texts {
    pub(in crate::infrastructure::facts) fn encode(&self) -> Value {
        let macros: Vec<Value> = self.macros.iter().map(|(name, arms)| json!([name, arms.iter().map(piece).collect::<Vec<_>>()])).collect();
        let bodies: Vec<Value> = self.bodies.iter().map(|body| json!([body.start, body.include, piece(&body.piece), body.names])).collect();
        json!([macros, self.aliases, self.dynamic_names, bodies, self.standard])
    }

    /// The read `value` holds, or none when it is not the value of [`Texts::encode`].
    pub(in crate::infrastructure::facts) fn decode(value: &Value) -> Option<Self> {
        let [macros, aliases, dynamic_names, bodies, standard] = value.as_array()?.as_slice() else { return None };
        let named = |value: &Value| match value.as_array()?.as_slice() {
            [name, arms] => Some((name.as_str()?.to_owned(), list(arms, decode_piece)?)),
            _ => None,
        };
        let alias = |value: &Value| match value.as_array()?.as_slice() {
            [given, named] => Some((given.as_str()?.to_owned(), named.as_str()?.to_owned())),
            _ => None,
        };
        let body = |value: &Value| match value.as_array()?.as_slice() {
            [start, include, held, names] => Some(Body { start: small(start)?, include: include.as_u64()?, piece: decode_piece(held)?, names: list(names, small)? }),
            _ => None,
        };
        Some(Self { macros: list(macros, named)?.into_iter().collect(), aliases: list(aliases, alias)?.into_iter().collect(), dynamic_names: dynamic_names.as_bool()?, bodies: list(bodies, body)?, standard: list(standard, small)? })
    }
}

fn piece(piece_of: &Piece) -> Value {
    let Weight { ints, ops, closures, tokens } = piece_of.own;
    let calls: Vec<Value> = piece_of.calls.iter().map(|call| json!([call.name, piece(&call.args)])).collect();
    let vars: Vec<(u32, u64)> = piece_of.vars.iter().map(|(extra, uses)| (*extra, *uses)).collect();
    json!([ints, ops, closures, tokens, vars, calls, piece_of.groups.iter().map(piece).collect::<Vec<_>>()])
}

fn list<T>(value: &Value, one: impl Fn(&Value) -> Option<T>) -> Option<Vec<T>> {
    value.as_array()?.iter().map(one).collect()
}

fn small(value: &Value) -> Option<u32> {
    u32::try_from(value.as_u64()?).ok()
}

fn decode_piece(value: &Value) -> Option<Piece> {
    let [ints, ops, closures, tokens, vars, calls, groups] = value.as_array()?.as_slice() else { return None };
    let own = Weight { ints: ints.as_u64()?, ops: ops.as_u64()?, closures: closures.as_u64()?, tokens: tokens.as_u64()? };
    let var = |value: &Value| match value.as_array()?.as_slice() {
        [extra, uses] => Some((u32::try_from(extra.as_u64()?).ok()?, uses.as_u64()?)),
        _ => None,
    };
    let call = |value: &Value| match value.as_array()?.as_slice() {
        [name, args] => Some(Call { name: name.as_str()?.to_owned(), args: decode_piece(args)? }),
        _ => None,
    };
    Some(Piece { own, vars: list(vars, var)?.into_iter().collect(), calls: list(calls, call)?, groups: list(groups, decode_piece)? })
}
