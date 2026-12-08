package demo

import other.Source

class Session(private val channel: Source) {
    suspend fun awaitAtLeast(min: Int): Boolean {
        if (channel.remaining >= min) return true
        channel.awaitContent(min)
        return channel.remaining >= min
    }
}
