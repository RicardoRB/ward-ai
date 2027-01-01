actual class JvmSink {
    actual fun writeByte(source: Byte, count: Int) = commonWriteByte(source, count)
    actual fun writeInt(source: Int, count: Int) = commonWriteInt(source, count)
    actual fun writeLong(source: Long, count: Int) = commonWriteLong(source, count)
    actual fun writeShort(source: Short, count: Int) = commonWriteShort(source, count)
    actual fun writeChar(source: Char, count: Int) = commonWriteChar(source, count)
    actual fun writeFloat(source: Float, count: Int) = commonWriteFloat(source, count)
}

actual class OtherSink {
    actual fun writeByte(source: Byte, count: Int) = nativeWriteByte(source, count)
    actual fun writeInt(source: Int, count: Int) = nativeWriteInt(source, count)
    actual fun writeLong(source: Long, count: Int) = nativeWriteLong(source, count)
    actual fun writeShort(source: Short, count: Int) = nativeWriteShort(source, count)
    actual fun writeChar(source: Char, count: Int) = nativeWriteChar(source, count)
    actual fun writeFloat(source: Float, count: Int) = nativeWriteFloat(source, count)
}
