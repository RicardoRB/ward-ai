package fixture

fun load(): Int {
    try {
        return 1
    } finally {
        cleanup()
    }
}
// return 2
val ward1032_0 = "return 2"
/*
package fixture

fun load(): Int {
    try {
        return 1
    } finally {
        return 2
    }
}
*/
val ward1032Block = """
package fixture

fun load(): Int {
    try {
        return 1
    } finally {
        return 2
    }
}
"""

fun count(map: MutableMap<String, Int>, key: String, items: List<Int>) {
    try {
        work()
    } finally {
        map.compute(key) { _, current ->
            if (current == null) {
                return@compute null
            }
            current - 1
        }
        items.forEach each@{
            if (it == 0) return@each
        }
        items.forEach { if (it == 0) return@forEach }
        run(fun() { return })
        fun log() {
            return
        }
    }
}
