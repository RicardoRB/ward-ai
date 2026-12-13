/** The limit. */
val limit: Int = 3

private val secret: Int = 1

/** A user. */
class User {
  /** The name. */
  val name: String = ""

  private var age: Int = 0

  internal val tag: String = ""

  protected val mark: String = ""

  fun greet(): String {
    val message = "hi"
    return message
  }
}

class Base : Parent() {
  override val sides: Int = 4
}

private class Hidden {
  val inside: Int = 0
}

/** Mirrors an expect. */
class Mirror {
  actual val size: Int = 0
}
