package fixture

class Counter {
    private fun reset() = 0
    fun total() = 1
}

@Composable private fun Unused() {}

@Composable
private fun UnusedOnOwnLine() {}

class Screen {
    @Composable
    private fun Header() {}
}
