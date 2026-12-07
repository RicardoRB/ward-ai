fun work(path: String): String {
    val unused = 1
    var counter = 0
    counter = 2
    return path
}

fun neverRead(other: Navigator) {
    val unusedBeside = other.current()
    screen(navigateUp = other::pop)
}
