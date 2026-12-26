package fixture

fun f(items: List<String>, table: Map<String, Int>) {
    val a = items.get(0)
    val b = table.get("k")
    val c = listOf(1, 2).get(0)
}

class Grid {
    operator fun get(at: Int): Int = at
}

class Cache(private val entries: HashMap<String, Int>) {
    private val names = mutableMapOf<Int, String>()
    fun entry() = this.entries.get("a")
    fun name() = names.get(1)
    fun cell(grid: Grid) = grid.get(0)
    fun fresh() = ArrayList<Int>().get(0)
}
