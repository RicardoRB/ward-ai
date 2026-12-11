package fixture

class Counter {
    private fun reset() = 0
    fun total() = reset()
}

@Composable private fun Shown() {}

fun Page() = Shown()

@Preview
@Composable
private fun PagePreview() {}

@Preview @Composable private fun InlinePreview() {}

class Panel {
    @Preview
    @Composable
    private fun PanelPreview() {}
}

private fun main() {
    println("run")
}
