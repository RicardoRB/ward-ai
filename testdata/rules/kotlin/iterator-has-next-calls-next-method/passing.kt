package fixture

class Bad(private val items: List<Int>) : Iterator<Int> {
    private var index = 0
    override fun hasNext(): Boolean {
        return index < items.size
    }
    override fun next(): Int = items[index++]
}
// override fun hasNext(): Boolean {
val ward1032_0 = "override fun hasNext(): Boolean {"
/*
package fixture

class Bad(private val items: List<Int>) : Iterator<Int> {
    private var index = 0
    override fun hasNext(): Boolean {
        return items.size > index && next() > 0
    }
    override fun next(): Int = items[index++]
}
*/
val ward1032Block = """
package fixture

class Bad(private val items: List<Int>) : Iterator<Int> {
    private var index = 0
    override fun hasNext(): Boolean {
        return items.size > index && next() > 0
    }
    override fun next(): Int = items[index++]
}
"""
