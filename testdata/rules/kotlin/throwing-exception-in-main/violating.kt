package fixture

fun main() {
    throw IllegalStateException("boom")
}
fun main(args: Array<String>) {
    if (args.isEmpty()) {
        throw IllegalArgumentException()
    }
}
