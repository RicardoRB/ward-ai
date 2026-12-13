package fixture

fun spin(flag: Boolean) {
    while (flag) {
        println(1)
    }
}

fun commentedWhile(flag: Boolean) {
    while (flag) {
        // nothing yet
    }
}

fun drain(source: Source, buffer: Buffer) {
    while (source.read(buffer, 8192L) != -1L) {
    }
}
