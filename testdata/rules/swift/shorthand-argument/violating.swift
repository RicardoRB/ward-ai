let totals = values.map {
    let doubled = $0 * 2
    let shifted = doubled + 1
    let clamped = min(shifted, 100)
    let floored = max(clamped, 0)
    return floored
}
