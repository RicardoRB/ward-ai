class Point(val x: Int, val y: Int, val z: Int, val w: Int)

fun draw(a: Int, b: Int, c: Int, d: Int) {}

fun use() {
    val p = Point(1, 2, 3, 4)
    draw(5, 6, 7, 8)
}

fun report(level: Int, code: Int, line: Int, column: Int, vararg notes: String) {}

fun warn() {
    report(1, 404, 12, 8, "missing", "ignored")
}

class Turtle {
    fun move(x: Int, y: Int, speed: Int, angle: Int) {}

    fun start() {
        this.move(0, 0, 5, 90)
    }

    companion object {
        fun at(x: Int, y: Int, speed: Int, angle: Int) = Turtle()
    }
}

val origin = Turtle.at(0, 0, 1, 0)

class Painter(private val canvas: Canvas) {
    fun paint() {
        canvas.line(0, 0, 10, 10)
    }
}
