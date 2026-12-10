package fixture

class Empty : Iterator<Int> {
    override fun hasNext(): Boolean = false
    override fun next(): Int = 0
}

class Outer {
    fun block(): Iterator<Int> {
        return object : Iterator<Int> {
            override fun hasNext(): Boolean = false
            override fun next(): Int = 0
        }
    }

    fun expression(): Iterator<Int> = object : Iterator<Int> {
        override fun hasNext(): Boolean = false
        override fun next(): Int = 0
    }

    fun local(): Iterator<Int> {
        fun inner(): Iterator<Int> = object : Iterator<Int> {
            override fun hasNext(): Boolean = false
            override fun next(): Int = 1
        }
        return inner()
    }
}
