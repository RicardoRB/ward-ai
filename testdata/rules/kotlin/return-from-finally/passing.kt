package fixture

fun load(): Int {
    try {
        return 1
    } finally {
        cleanup()
    }
}
// return 2
val ward1032_0 = "return 2"
/*
package fixture

fun load(): Int {
    try {
        return 1
    } finally {
        return 2
    }
}
*/
val ward1032Block = """
package fixture

fun load(): Int {
    try {
        return 1
    } finally {
        return 2
    }
}
"""
