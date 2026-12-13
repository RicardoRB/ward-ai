package fixture

// first line
// second line

/* block */

/** Documented. */
class A

/** Documented. */

// separated from the KDoc by a blank line
val a = 1

/* first block */

/* second block */
val b = 2

fun packed(a: Int): Int {
  val b = a // trailing
  /* ktlint-enable no-multi-spaces */
  return b
}

// ktlint-disable filename
/* A header. */
val header = 1
