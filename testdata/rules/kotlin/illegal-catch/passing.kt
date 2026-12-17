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

suspend fun <T> runCatchingSuspend(block: suspend () -> T): Result<T> = try {
    Result.success(block())
} catch (cancellation: CancellationException) {
    throw cancellation
} catch (exception: Exception) {
    Result.failure(exception)
}
// } catch (e: Exception) {
val ward1032_0 = "} catch (e: Exception) {"
