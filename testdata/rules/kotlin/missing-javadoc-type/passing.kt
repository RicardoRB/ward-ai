/** Documented. */
class Documented {
}

/** Documented object. */
object Shared {
}

private class Hidden {
}

private class Hidden {
    class Nested
}

internal object Inner {
    class N

    object Deeper {
        class Deepest
    }
}

/** Runs. */
fun scopes() {
    class Local {
        inner class Deep
    }
    val o = object {
        inner class X
    }
    println(o)
}
