fun work(path: String): String {
    val used = path.length
    return used.toString()
}

class Counter {
    var count: Int = 0
        get() = field + 1
        set(amount) {
            field = amount
        }
    val label: String
        get() = "counter"
    var name: String = ""
        private set
}

fun bound(n: Navigator) {
    val nav = n.current()
    screen(navigateUp = nav::pop)
}

fun boundTopLevel(n: Navigator) {
    val nav = n.current()
    val action = nav::pop
    action()
}

class Shadow {
    val state by lazy { 1 }

    fun read() = when (val state = state) {
        else -> state
    }

    fun init() {
        val state = state
        println(state)
    }
}

interface Reply {
    val code: Int
}

fun reply(source: () -> Int): Reply {
    val code = source()
    return object : Reply {
        override val code: Int = code
    }
}
