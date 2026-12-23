/** The limit. */
val limit: Int = 3

private val secret: Int = 1

private fun hidden(): Int = secret

/** A user. */
open class User {
  /** The name. */
  val name: String = ""

  private val age: Int = 0

  internal val tag: String = ""

  protected val mark: String = ""

  fun greet(): String {
    val message = "hi"
    return message + age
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

/** Generator. */
class Generator {
  private companion object {
    const val FQN = "a.b.C"
  }
}

/** Parser. */
class Parser {
  internal companion object {
    val size = 1
  }
}
