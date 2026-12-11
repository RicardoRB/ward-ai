fn set(c: bool) -> bool {
    let mut done = false;
    if c {
        done = true;
    } else {
        done = false;
    }
    done
}

fn set_field(c: bool, state: &mut State) {
    if c {
        state.on = false;
    } else {
        state.on = true;
    }
}

struct State {
    on: bool,
}
