suspend fun answer(): Int {
    return 42
}

suspend fun log(): Int {
    println("x")
    return 1
}

fun plain() {}

suspend fun viaPlain() {
    plain()
}

class Plain {
    suspend fun load(): Int {
        return 1
    }
}

interface Mixed {
    private suspend fun helper() {}
}

suspend fun scoped(scope: CoroutineScope): Boolean {
    return scope.coroutineContext.isActive
}
