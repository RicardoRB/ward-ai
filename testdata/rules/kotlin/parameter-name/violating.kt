package fixture

fun send(Message: String, retry_count: Int) {
    deliver(Message, retry_count)
}
