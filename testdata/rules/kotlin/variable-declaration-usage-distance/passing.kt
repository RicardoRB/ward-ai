fun total(values: List<Int>): Int {
    var sum = 0
    sum += values.first()
    return sum
}

open class Base

class Cursor : Base() {
    var offset: Long = 0L
    var start = -1
    var end = -1

    fun first(): Int = 1

    fun second(): Int = 2

    fun third(): Int = 3

    fun reset() {
        offset = 0L
    }
}

fun readHeader(source: Source): Long {
    var size = source.readIntLe().toLong()
    var count = source.readIntLe().toLong()
    var offset = source.readIntLe().toLong()
    var limit = source.readIntLe().toLong()
    return size + count + offset + limit
}
