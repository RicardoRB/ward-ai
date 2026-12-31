package fixture

fun start(scope: CoroutineScope) = scope.launch { println("x") }
// fun start() = GlobalScope.launch { println("x") }
val ward1032_0 = "fun start() = GlobalScope.launch { println(\"x\") }"

fun context() {
    val inherited = GlobalScope.coroutineContext
    println(GlobalScope.isActive)
}
