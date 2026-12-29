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
