class Chart(private val surface: Surface) {
    fun border() {
        surface.line(0, 0, 100, 100)
        outline(1, 2, 3, 4)
    }
}
