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

class Alone {
    fun joinAll(a: String, b: String, c: String, d: String, e: String): String = a + b + c + d + e
}

fun two(target: Alone) = target.joinAll("a", "b", "c", "d", "e")

fun four() = Alone().joinAll("a", "b", "c", "d", "e")

fun five() {
    val made = Alone()
    made.joinAll("a", "b", "c", "d", "e")
}

class Holder(private val joiner: Alone) {
    private val spare: Alone = Alone()
    private val lazyFree = Alone()

    fun run() {
        joiner.joinAll("a", "b", "c", "d", "e")
        spare.joinAll("a", "b", "c", "d", "e")
        lazyFree.joinAll("a", "b", "c", "d", "e")
    }
}

fun maybe(target: Alone?) = target?.joinAll("a", "b", "c", "d", "e")

private val shared = Alone()

fun fromTopLevel() = shared.joinAll("a", "b", "c", "d", "e")

class Tally(val a: Json, val b: Json, val c: Json, val d: Json)

class Ledger(private val entry: Json) : Unlisted() {
    fun tally() = Tally(entry, entry, entry, entry)
}

fun stack(a: Int, b: Int, c: Int, d: Int) {}

fun Crate.pile() {
    stack(1, 2, 3, 4)
}

abstract class Valve : Unlisted() {
    fun turn() = spin(1, 2, 3, 4)

    abstract fun spin(a: Int, b: Int, c: Int, d: Int): Int

    /** Stops the valve. */
    abstract fun stop()
}
