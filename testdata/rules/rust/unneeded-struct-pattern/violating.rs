pub fn describe(state: State) -> u8 {
    match state {
        State::Idle {} => 0,
        State::Busy { .. } => 1,
        State::Done => 2,
    }
}

pub fn is_idle(state: State) -> bool {
    matches!(state, State::Idle {})
}
