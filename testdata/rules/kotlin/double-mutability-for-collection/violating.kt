package fixture

class Registry {
    val items: MutableList<String> = mutableListOf()
    val byName = mutableMapOf<String, Int>()
    private val hidden: MutableList<String> = mutableListOf()
    fun local(): Int {
        val inner: MutableList<Int> = mutableListOf()
        return inner.size
    }
}

class Views {
    val filled = mutableListOf(1).apply { add(2) }
    val wide: MutableCollection<Int> = mutableListOf()
    val again = mutableListOf(1).toList().toMutableList()
}

class Sized {
    val qualified: java.util.List<String> = mutableListOf()
    val listed = mutableListOf(listOf(1).size)
}
