class Library {
    val books = mutableListOf<String>()

    inner class Shelf(val label: String) {
        // books are not read here
        fun describe() = label + "books"
    }
}

open class Base

class Child : Base() {
    inner class Part {
        fun size() = 1
    }
}
