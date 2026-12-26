class Point(val x: Int, val y: Int, val z: Int, val w: Int)

fun draw(a: Int, b: Int, c: Int, d: Int) {}

fun use() {
    val p = Point(x = 1, y = 2, z = 3, w = 4)
    draw(5, 6, 7, d = 8)
    draw(1, 2, 3, d = 4)
    val text = "draw(1, 2, 3, 4)"
    // draw(1, 2, 3, 4) is the call of the old version
}

class Logger {
    fun trace(a: Int, b: Int, c: Int, d: Int) {}
}

fun forward(logger: java.util.logging.Logger) {
    logger.trace(1, 2, 3, 4)
}
