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

    private abstract inner class Reader {
        fun count() = books.size
    }

    private inner class ListReader : Reader() {
        fun size() = 1
    }

    inner class Tagged : Reader() {
        fun size() = 2
    }

    @Marked("inner")
    class Annotated(val x: Int)
}

annotation class Marked(val value: String)
