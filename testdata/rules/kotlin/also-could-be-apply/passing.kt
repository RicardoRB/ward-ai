package fixture

fun f(config: Config, log: Log) {
    config.also { log.info("built") }
    config.also { it.name = "ward"; log.info(it) }
    config.also { value -> value.name = "ward" }
    config.apply { name = "ward" }
    config.also {
        println("start")
        it.name = "ward"
    }
    // config.also { it.name = "ward" }
    val text = "config.also { it.name = 1 }"
}

fun g(list: List<Int>): ArrayList<Int> = ArrayList<Int>().also { it.addAll(this) }

fun Source.h(): Target = Target().also { it.source = this }
