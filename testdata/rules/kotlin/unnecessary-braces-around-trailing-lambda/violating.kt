package fixture

fun f(xs: List<Int>) {
    val a = xs.map({ it + 1 })
    val b = xs.fold(0, { acc, x -> acc + x })
    xs.forEach({ println(it) })
}

fun register(name: String, action: () -> Unit) {}

class Task(val id: Int, val body: () -> Unit)

class Menu {
    fun item(label: String, action: () -> Unit) {}

    fun build() {
        register("open", { })
        val task = Task(1, { })
        this.item("Close", { })
    }
}

class Jobs(private val pool: java.util.concurrent.Executor) {
    fun start() {
        pool.execute({ })
    }
}

class Roster {
    private val names: List<String> = emptyList()

    fun show(xs: List<Int>) {
        listOf(1, 2).map({ it + 1 })
        xs.filter { it > 0 }.map({ it * 2 })
        names.forEach({ println(it) })
        "title".let({ println(it) })
    }
}

class Bell {
    fun ring(times: Int, after: () -> Unit) {}
}

fun typed(bell: Bell, spare: Bell?) {
    bell.ring(1, { })
    spare?.ring(1, { })
}

fun constructed() {
    Bell().ring(1, { })
    val made = Bell()
    made.ring(1, { })
}

class Tower(private val bell: Bell) {
    private val second = Bell()

    fun noon() {
        bell.ring(12, { })
        second.ring(12, { })
    }
}

fun index(count: Int) {
    (0 until count).associateBy({ it }, { it })
    (0..count).associateBy({ it }, { it })
}
