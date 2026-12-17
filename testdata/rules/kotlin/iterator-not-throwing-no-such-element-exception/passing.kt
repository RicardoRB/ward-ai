package fixture

class Empty : Iterator<Int> {
    override fun hasNext(): Boolean = false
    override fun next(): Int = if (hasNext()) 0 else throw NoSuchElementException()
}

class Outer {
    fun make(): Iterator<Int> {
        return object : Iterator<Int> {
            override fun hasNext(): Boolean = false
            override fun next(): Int = throw NoSuchElementException()
        }
    }

    fun other() = 0
}

class Wrapper(private val delegate: Iterator<Int>) : Iterator<Int> {
    override fun hasNext(): Boolean = delegate.hasNext()
    override fun next(): Int = delegate.next()
}

class Forwarding(private val delegate: Iterator<Int>) : Iterator<Int> {
    override fun hasNext(): Boolean = delegate.hasNext()
    override fun next(): Int {
        return delegate.next()
    }
}
// override fun next(): Int = 0
val ward1032_0 = "override fun next(): Int = 0"
