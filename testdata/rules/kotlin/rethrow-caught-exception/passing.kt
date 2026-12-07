package fixture

fun load(path: String) {
    try {
        read(path)
    } catch (e: Exception) {
        throw IllegalStateException("failed", e)
    }
}

fun letThrough(path: String) {
    try {
        read(path)
    } catch (e: CancellationException) {
        throw e
    } catch (e: Exception) {
        log(e)
    }
}

fun letThroughToThrowable(path: String) {
    try {
        read(path)
    } catch (e: CancellationException) {
        throw e
    } catch (e: Throwable) {
        log(e)
    }
}

fun letThroughNearest(path: String) {
    try {
        read(path)
    } catch (e: java.io.FileNotFoundException) {
        throw e
    } catch (e: java.io.IOException) {
        log(e)
    }
}

fun letThroughSeveral(path: String) {
    try {
        read(path)
    } catch (e: IllegalArgumentException) {
        throw e
    } catch (e: IllegalStateException) {
        log(e)
    } catch (e: RuntimeException) {
        log(e)
    }
}

fun letThroughCustom(path: String) {
    try {
        read(path)
    } catch (e: AppFailure) {
        throw e
    } catch (e: Exception) {
        log(e)
    }
}

open class AppException(message: String) : RuntimeException(message)

open class NotFoundException : AppException("missing")

class GoneException : NotFoundException()

fun projectParent(path: String) {
    try {
        read(path)
    } catch (e: NotFoundException) {
        throw e
    } catch (e: AppException) {
        log(e)
    }
}

fun projectGrandParent(path: String) {
    try {
        read(path)
    } catch (e: GoneException) {
        throw e
    } catch (e: AppException) {
        log(e)
    }
}

fun projectRuntime(path: String) {
    try {
        read(path)
    } catch (e: GoneException) {
        throw e
    } catch (e: RuntimeException) {
        log(e)
    }
}
