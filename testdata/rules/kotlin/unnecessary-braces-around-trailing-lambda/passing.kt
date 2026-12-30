package fixture

fun f(xs: List<Int>, run: (Int) -> Int) {
    val a = xs.map { it + 1 }
    val b = xs.fold(0) { acc, x -> acc + x }
    val c = xs.map(run)
    val d = xs.fold(0, ::plus)
    val e = apply(callback = { it })
    val g = xs.map({ it }) { it }
    // xs.map({ it + 1 })
    val text = "xs.map({ it + 1 })"
}

fun plus(a: Int, b: Int) = a + b

fun apply(callback: (Int) -> Int) = callback(1)

fun listen(type: String, callback: (Int) -> Unit, capture: Boolean = false) {}

fun register() {
    listen("click", { println(it) })
}

fun attach(target: Target) {
    target.addEventListener("click", { refresh() })
    subscribe("topic", { refresh() })
}

fun each(callback: () -> Unit, vararg extras: Int) {}

fun handlers(vararg all: () -> Unit) {}

fun chain() {
    each({ })
    handlers({ }, { })
}

class Job {
    fun run(step: () -> Unit, retries: Int = 0) {}

    fun start() {
        run({ })
    }
}

fun launch(job: Job) {
    job.run({ })
}

class Factory {
    fun lists() {
        java.util.Arrays.asList({ 1 })
    }
}

class Planner(private val queue: Queue) {
    fun plan() {
        queue.run({ })
        val pending = queue.load()
        pending.map({ it })
    }
}

class Gong {
    fun strike(after: () -> Unit, times: Int = 1) {}
}

fun strikes(gong: Gong, spare: Gong?) {
    gong.strike({ })
    spare?.strike({ })
    Gong().strike({ })
    val made = Gong()
    made.strike({ })
}

class Temple(private val gong: Gong) {
    private val second = Gong()

    fun dawn() {
        gong.strike({ })
        second.strike({ })
    }
}

fun indexUnknown() {
    load().associateBy({ it }, { it })
    (first()..last()).associateBy({ it }, { it })
}
