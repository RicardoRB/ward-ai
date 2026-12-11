package fixture

fun load(path: String) {
    try {
        read(path)
    } catch (e: IllegalStateException) {
        throw IllegalArgumentException(e)
    }
}
// } catch (e: IllegalStateException) {
val ward1032_0 = "} catch (e: IllegalStateException) {"
/*
package fixture

fun load(path: String) {
    try {
        read(path)
    } catch (e: IllegalStateException) {
        throw IllegalStateException(e)
    }
}
*/
val ward1032Block = """
package fixture

fun load(path: String) {
    try {
        read(path)
    } catch (e: IllegalStateException) {
        throw IllegalStateException(e)
    }
}
"""
