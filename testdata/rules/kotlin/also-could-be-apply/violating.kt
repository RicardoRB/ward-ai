package fixture

fun f(config: Config) {
    config.also { it.name = "ward" }
    val target = Target().also {
        it.size = 1
        it.enable()
    }
    val other = Target().also { it.size = 2; it.name = "x" }
}
