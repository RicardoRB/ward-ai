class App {
    protected val name = System.getProperty("x")
    fun title() = System.lineSeparator()
}

fun host() {
    class Inner {
        val leaked = System.getProperty("z")
    }
}

interface Named {
    fun title() = System.lineSeparator()
}
