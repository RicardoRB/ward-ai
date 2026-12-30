import java.util.logging.Level
import java.util.logging.Logger
import legacy.Stamp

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

class Ledger {
    fun add(tag: String, vararg parts: String) {}
}

class Books(private val ledger: Ledger) {
    private val spare = Ledger()

    fun write(other: Ledger?) {
        ledger.add("a", "b", "c", "d", "e")
        spare.add("a", "b", "c", "d", "e")
        other?.add("a", "b", "c", "d", "e")
        Ledger().add("a", "b", "c", "d", "e")
        val made = Ledger()
        made.add("a", "b", "c", "d", "e")
    }
}

class Mixer {
    fun mix(a: Int, b: Int, c: Int, d: Int) {}
}

fun shadowed(mixer: Mixer, rows: List<Sink>, sink: Sink) {
    rows.forEach { mixer -> mixer.mix(1, 2, 3, 4) }
    with(sink) {
        val mixer: Sink = sink
        mixer.mix(1, 2, 3, 4)
    }
}

fun reassigned(other: Sink) {
    var mixer = Mixer()
    mixer = other.mixer()
    mixer.mix(1, 2, 3, 4)
}

class Deferred {
    private val mixer by lazy { Mixer() }

    fun go() {
        mixer.mix(1, 2, 3, 4)
    }
}

class Desk {
    class Pen {
        fun draw(a: Int, b: Int, c: Int, d: Int) {}
    }
}

fun sketch(pen: Pen) {
    pen.draw(1, 2, 3, 4)
}

class Courier : Carrier() {
    fun stamp(mark: String) {}

    fun weigh(a: Int, b: Int, c: Int, d: Int) {}
}

fun deliver(courier: Courier) {
    courier.send(1, 2, 3, 4)
    courier.weigh(1, 2, 3, 4)
}

class Stamp {
    fun press(a: Int, b: Int, c: Int, d: Int) {}
}

fun seal(stamp: Stamp) {
    stamp.press(1, 2, 3, 4)
    Stamp().press(1, 2, 3, 4)
}

class Painter(private val mixer: Mixer, private val canvas: Sink) {
    fun repaint() {
        with(canvas) {
            mixer.mix(1, 2, 3, 4)
        }
    }
}

class Spread(vararg val parts: Any)

class Fan(vararg val blades: Any) : Unlisted() {
    fun spread() = Spread(1, 2, 3, 4)
}

fun heap(vararg parts: Int) {}

fun Crate.gather() {
    heap(1, 2, 3, 4)
}
