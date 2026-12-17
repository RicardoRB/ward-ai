let short = values.map { $0 * 2 }

let named = values.map { value in
    let doubled = value * 2
    let shifted = doubled + 1
    let clamped = min(shifted, 100)
    let floored = max(clamped, 0)
    return floored
}

let labels = values.map { value in
    let doubled = value * 2
    let shifted = doubled + 1
    let clamped = min(shifted, 100)
    let floored = max(clamped, 0)
    return "$0 is \(floored)"
}

// values.map { $0 } is only a comment
