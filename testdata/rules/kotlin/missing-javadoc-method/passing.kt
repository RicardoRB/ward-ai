/** Documented. */
fun top() {}

private fun hidden() {}

/** Tools. */
class Tools : Base() {
  /** Runs. */
  fun run() {
    fun local() {}
  }

  override fun toString(): String = "tools"

  private fun inner() {}

  internal fun shared() {}

  protected fun guarded() {}
}

private class Hidden {
  fun inside() {}
}

/** Mirrors an expect. */
class Mirror {
  actual fun size(): Int = 0
}

actual fun mirrored() {}

class Checks {
  @Test
  fun readsBack() {}

  @Benchmark fun encodes() {}
}

/** Runs. */
fun locals() {
    class Local {
        fun helper() {}
    }
    val o = object : Runnable {
        override fun run() {}

        fun extra() {}
    }
    println(o)
}

/** Holds a task. */
val task = object : Runnable {
    override fun run() {}

    fun extra() {}
}

/** A step. */
enum class Step {
  FIRST {
    fun onlyHere() {}
  }
}
