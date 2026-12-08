package demo

import other.Source

class Session(private val channel: Source) {
    suspend fun peekAtLeast(min: Int): Boolean {
        return channel.peek(min)
    }
}
