fun entries(pairs: Map<String, Int>): List<String> {
    val listener = object : Runnable {
        var calls = 0
        override fun run() {
            calls += 1
        }
    }
    listener.run()
    return pairs.map { (key, value) -> key + value }
        .filter { text: String -> text.isNotEmpty() }
}

object Registry {
    private val names = mutableListOf<String>()

    fun add(name: String) {
        names.add(name)
    }
}
