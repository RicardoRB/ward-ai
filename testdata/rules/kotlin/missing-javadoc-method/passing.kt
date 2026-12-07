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
