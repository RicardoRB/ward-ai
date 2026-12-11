package fixture

fun load(path: String) {
    try {
        read(path)
    } finally {
        cleanup()
    }
}
// throw IllegalStateException("cleanup failed")
val ward1032_0 = "throw IllegalStateException(\"cleanup failed\")"
/*
package fixture

fun load(path: String) {
    try {
        read(path)
    } finally {
        throw IllegalStateException("cleanup failed")
    }
}
*/
val ward1032Block = """
package fixture

fun load(path: String) {
    try {
        read(path)
    } finally {
        throw IllegalStateException("cleanup failed")
    }
}
"""
