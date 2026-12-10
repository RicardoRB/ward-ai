package example

val map: Map<
    String,
    List<Int>
> = emptyMap()

val nested: Map<
    String,
    Map<String, Int>
>? = null

fun <T> build(
    items: List<
        T
    >,
): List<
    T
> = items

class Box<
    T,
    R
>(val value: T)

val created = Box<
    String,
    Int
>("a")

val call = listOf<
    String
>("a", "b")

typealias Pair2 = Map<
    String,
    Int
>
