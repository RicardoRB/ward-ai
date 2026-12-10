annotation class Tag(val value: String)

@Tag("annotation-value")
@Tag("annotation-value")
@Tag("annotation-value")
fun send(key: String) = key.length

fun run() {
  send("user-name")
  send("user-name")
  send("abcd")
  send("abcd")
  send("abcd")
}
