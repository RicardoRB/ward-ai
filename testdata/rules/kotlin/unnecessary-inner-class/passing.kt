class Library<T>(private val owner: String) {
    val books = mutableListOf<String>()

    inner class Reads {
        fun count() = books.size
    }

    inner class Labelled {
        fun library() = this@Library
    }

    inner class Typed {
        fun first(items: List<T>) = items.first()
    }

    inner class Constructed {
        fun owner() = owner
    }

    class Nested {
        fun size() = 1
    }
}
