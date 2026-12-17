pub fn describe(state: State) -> u8 {
    match state {
        State::Idle => 0,
        State::Busy { .. } => 1,
        State::Named { name } => name,
    }
}

pub fn make() -> Plain {
    let Plain {} = value();
    Plain {}
}

// State::Idle {}
pub const TEXT: &str = "State::Idle {}";
