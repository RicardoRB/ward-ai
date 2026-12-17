func collect(flags: [Bool]) {
    if flags[0] { record(0) }
    if flags[1] { record(1) }
    if flags[2] { record(2) }
    if flags[3] { record(3) }
    if flags[4] { record(4) }
    if flags[5] { record(5) }
    if flags[6] { record(6) }
}

func late(flags: [Bool]) {
    let handler = {
        if flags[0] { record(0) }
        if flags[1] { record(1) }
        if flags[2] { record(2) }
        if flags[3] { record(3) }
        if flags[4] { record(4) }
        if flags[5] { record(5) }
        if flags[6] { record(6) }
        if flags[7] { record(7) }
        if flags[8] { record(8) }
    }
    handler()
}

func guarded(flags: [Bool]) {
    guard flags.count > 0, flags[0] else { return }
    switch flags.count {
    case 1: record(1)
    case 2: record(2)
    default: record(3)
    }
}

let text = "if a { b() } if a { b() } if a { b() } if a { b() } if a { b() } if a { b() } if a { b() } if a { b() }"
// if a { b() } if a { b() } if a { b() } if a { b() } if a { b() } if a { b() } if a { b() } if a { b() }
