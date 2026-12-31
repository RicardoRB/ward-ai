package fixture

/**
 * Formats the value.
 *
 * @param value the value to format, which may be
 *     long enough to wrap onto a second line
 * @return the formatted value
 */
fun format(value: String): String = value

// @param value the value
// long enough to wrap
val text = "@param value the value\n long enough"

/**
 * Summary.
 *
 * @return the value, as in
 *     <pre>
 * first();
 *   second();
 * </pre>
 */
fun sample(): Int = 0
