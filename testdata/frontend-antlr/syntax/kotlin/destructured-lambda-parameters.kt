package example

fun a() = combine(flowA, flowB, flowC) { a, (b, c), d -> a + b + c + d }

fun b() = pairs.map { (a, b), c -> a + b + c }

fun c() = pairs.fold(0) { a: Int, (b, c): Pair<Int, Int> -> a + b + c }

fun d() = pairs.map { a, (b: Int, c: Int), d -> a + b + c + d }

fun e() {
    combine(flowA, flowB, flowC) { a, (b, c), d -> a + b + c + d }
    val x = combine(flowA, flowB, flowC) { a, (b, c), d ->
        a + b + c + d
    }
    combine(flowA, flowB) { (a, b), c ->
        println(a)
    }.collect { }
    items.forEach { index, (key, value) -> println(key) }
    map.entries.fold(0) { acc, (k, v) -> acc + v }
    list.map { (_, c), _ -> c }
}

fun f() {
    combine(flowA, flowB, flowC) { a, (b, c), d, -> a + b + c + d }
    pairs.map { (a, b), -> a + b }
    pairs.map { a: Int, (b, c): Pair<Int, Int>,
        ->
        a + b + c
    }
}
