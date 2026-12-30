package fixture

fun start() = GlobalScope.launch { println("x") }

fun later() = GlobalScope.async { 1 }

fun both() = GlobalScope.launch { println(GlobalScope.isActive) }
