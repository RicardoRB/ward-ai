package demo

import library.Source

class Session(private val channel: Source) {
    suspend fun awaitAtLeast(min: Int): Boolean {
        channel.awaitContent(min)
        return true
    }
}
