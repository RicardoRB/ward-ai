package fixture

import java.io.IOException

fun load(path: String) {
    try {
        read(path)
    } catch (e: IOException) {
        log(e)
    } catch (e: IllegalStateException) {
        log(e)
    }
}
