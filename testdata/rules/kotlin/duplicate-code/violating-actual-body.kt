actual class JvmSink {
    actual fun writeAll(source: Source, count: Int): Long {
        return commonWriteAll(source, count)
    }
    actual fun writeSome(source: Source, count: Int) = commonWriteSome(source, count) + buffer.size
}

actual class OtherSink {
    actual fun writeAll(source: Source, count: Int): Long {
        return commonWriteAll(source, count)
    }
    actual fun writeSome(source: Source, count: Int) = commonWriteSome(source, count) + buffer.size
}
