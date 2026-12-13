package fixture

data class Point(val x: Int, val y: Int)

open class Base(val id: Int)

class Child(val id: Int) : Base(id)

class Service(val name: String) {
    fun run() {}
}

@Entity
class Row(val id: Int)

class Plain(id: Int)

class Empty

val text = "class Point(val x: Int)"
// class Point(val x: Int)

class Node(val mode: Int) {
    var index: Int = 0
    lateinit var parent: Node
}

class Counter(val start: Int) {
    val next: Int get() = start + 1
}
