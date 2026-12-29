class Page(private val button: Button) {
    fun bind() {
        button.onEvent("click", { redraw() })
        schedule(100, { redraw() })
    }
}

class Dispatch(private val job: Job, private val rows: Rows) {
    fun start() {
        job.run({ })
        rows.filter({ row -> row.visible })
        val loaded = load()
        loaded.map({ it })
        loaded.filter { true }.map({ it })
        source().forEach({ it.map({ }) })
    }
}

class Screen : Activity() {
    fun draw() {
        run({ })
        listOf(1).map({ it })
    }
}
