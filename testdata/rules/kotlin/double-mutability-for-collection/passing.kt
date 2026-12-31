package fixture

class Registry {
    val items: List<String> = listOf()
    val byName = mapOf<String, Int>()
    private val hidden: MutableList<String> = mutableListOf()
    fun local(): Int {
        val inner: MutableList<Int> = mutableListOf()
        return inner.size
    }
}

class Roots {
    val all: List<String>
        get() {
            val result = mutableListOf<String>()
            result.add("root")
            return result
        }

    init {
        val seen = mutableSetOf<String>()
        println(seen)
    }
}
// val items: MutableList<String> = mutableListOf()
val ward1032_0 = "val items: MutableList<String> = mutableListOf()"

private abstract class Element {
    val children: MutableList<String> = mutableListOf()
}

class Adapter : Base() {
    override val entries: MutableSet<String> = mutableSetOf()
}

class Views {
    val exposed: List<String> = mutableListOf()
    val optional: Set<Int>? = mutableSetOf<Int>()
    val entries: Map<String, Int> = hashMapOf()
    val copied = mutableListOf(1, 2).toList()
    val joined = mutableSetOf(1, 2).size
}
