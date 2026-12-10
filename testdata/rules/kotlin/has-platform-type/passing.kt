class App {








    private val secret = System.getProperty("x")
    protected val typed: String = System.getProperty("x")
    protected val kotlin = app.Repo.load()
    protected val annotated = System.getenv("x")
    protected val count = System.currentTimeMillis()
    private fun hidden() = System.lineSeparator()
    protected val unknown = javaCall()
}

class Locals {
    fun load() {
        val local = System.getProperty("x")
        listOf(1).forEach {
            val inner = System.lineSeparator()
        }
    }
}

open class Named {
    open val name: String = ""
}

class Sub : Named() {
    override val name = System.getProperty("x")
}

fun counter() = object : Iterator<String> {
    val inner = System.lineSeparator()
    override fun hasNext() = false
    override fun next(): String = inner
}
