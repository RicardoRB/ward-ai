package fixture

fun sum(): Int {
    val a = 1 + 2 + 3
    val b = -a
    return listOf(b).map { -it }.first()
}

fun title() {
    val text = StringBuilder()
    with(text) {
        +"Title:"
        +"Body"
    }
}

class Node

class Doc {
    val parts = mutableListOf<Node>()

    operator fun Node.unaryPlus() {
        parts += this
    }

    fun both(first: Node, second: Node) {
        +first
        -second
        parts.clear()
    }
}

fun Doc.extend(node: Node) {
    +node
    parts.clear()
}

fun sample(first: Node, second: Node): Doc =
    Doc().apply {
        +first
        +second
    }
