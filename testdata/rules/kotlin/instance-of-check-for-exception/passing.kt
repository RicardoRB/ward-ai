package fixture

fun load(path: String) {
    try {
        read(path)
    } catch (e: java.io.IOException) {
        retry()
    }
}
// } catch (e: Exception) {
val ward1032_0 = "} catch (e: Exception) {"
/*
package fixture

fun load(path: String) {
    try {
        read(path)
    } catch (e: Exception) {
        if (e is IOException) {
            retry()
        }
    }
}
*/
val ward1032Block = """
package fixture

fun load(path: String) {
    try {
        read(path)
    } catch (e: Exception) {
        if (e is IOException) {
            retry()
        }
    }
}
"""
