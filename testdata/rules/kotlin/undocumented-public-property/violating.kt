val limit: Int = 3

/** A user. */
class User {
  val name: String = ""

  /** Documented. */
  var age: Int = 0

  var nickname: String? = null

  companion object {
    const val ROLE: String = "user"
  }
}

interface Shape {
  val sides: Int
}
