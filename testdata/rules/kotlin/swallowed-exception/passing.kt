package fixture

fun load(path: String) {
    try {
        read(path)
    } catch (e: java.io.IOException) {
        println(e)
    }
    try {
        read(path)
    } catch (ignored: java.io.IOException) {
        println("skipped")
    }
    try {
        parse(path)
    } catch (e: NumberFormatException) {
        println("not a number")
    }
    try {
        read(path)
    } catch (e: java.io.IOException) {
        throw e
    }
}
// } catch (e: java.io.IOException) {
val ward1032_0 = "} catch (e: java.io.IOException) {"
/*
package fixture

fun load(path: String) {
    try {
        read(path)
    } catch (e: java.io.IOException) {
        println("failed")
    }
}
*/
val ward1032Block = """
package fixture

fun load(path: String) {
    try {
        read(path)
    } catch (e: java.io.IOException) {
        println("failed")
    }
}
"""

fun number(text: String) {
    try {
        parse(text)
    } catch (e: java.lang.NumberFormatException) {
        println("not a number")
    }
    try {
        parse(text)
    } catch (e: java.net.MalformedURLException) {
        println("not a url")
    }
}
