class Session : Connection() {
    fun close() {
        println("closing")
    }

    fun flush(target: Target) {
        with(target) { print("flushed") }
    }
}
