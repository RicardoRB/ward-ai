import java.util.logging.Level
import java.util.logging.Logger

class Point(val x: Int, val y: Int, val z: Int, val w: Int)

fun draw(a: Int, b: Int, c: Int, d: Int) {}

fun use() {
    val p = Point(x = 1, y = 2, z = 3, w = 4)
    draw(5, 6, 7, d = 8)
    draw(1, 2, 3, d = 4)
    val text = "draw(1, 2, 3, 4)"
    // draw(1, 2, 3, 4) is the call of the old version
}

class Brush {
    fun paint(a: Int, b: Int, c: Int, d: Int) {}
}

fun stroke() {
    paint(1, 2, 3, 4)
}

fun elements() {
    val primes = listOf(2, 3, 5, 7, 11)
    val bytes = byteArrayOf(1, 2, 3, 4, 5)
    val names = setOf("a", "b", "c", "d")
    val grid = arrayOf(1, 2, 3, 4)
}

fun total(vararg values: Int) = values.sum()

fun join(first: String, vararg rest: String) = first + rest.joinToString()

fun fill(a: Int, b: Int) {}

fun fill(vararg values: Int) {}

fun sums() {
    total(1, 2, 3, 4, 5)
    join("a", "b", "c", "d")
    fill(1, 2, 3, 4)
}

fun apply(action: (Int, Int, Int, Int) -> Unit) {
    action(1, 2, 3, 4)
}

class Forwarder(private val logger: Logger) {
    fun forward() {
        logger.logp(Level.INFO, "Forwarder", "forward", "done")
    }
}
