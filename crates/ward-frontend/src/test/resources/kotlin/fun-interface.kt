package example

fun interface Factory {
    fun create(): Int
}

fun interface Mapper<in A, out B> {
    fun map(value: A): B
}
