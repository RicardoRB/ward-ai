class App {
    fun f(p: String) {
        val a = p?.length
    }
}

class Literal {
    fun g() {
        val x = "a"
        x?.length
    }
}
