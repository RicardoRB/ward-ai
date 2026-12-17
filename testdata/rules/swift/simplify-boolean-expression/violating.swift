func check(flag: Bool) {
    if flag == true { return }
    if flag != false { return }
    if flag && true { return }
    if flag || false { return }
}
