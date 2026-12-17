val id = 1

class Box {
    private val size = 2

    fun total(items: List<Int>): Int {
        for (i in items) {
            println(i)
        }
        return items.sumOf { x -> x } + id + size
    }

    val text = "a"
    // val a = 1 is the old name
}
