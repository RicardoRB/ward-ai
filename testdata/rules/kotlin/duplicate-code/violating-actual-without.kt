class FirstSink {
    fun writeByteArray(source: ByteArray, offset: Int, count: Int) = commonWriteByteArray(source, offset, count)
    fun writeInt(source: Int, offset: Int, count: Int) = commonWriteInt(source, offset, count)
    fun writeLong(source: Long, offset: Int, count: Int) = commonWriteLong(source, offset, count)
    fun writeShort(source: Short, offset: Int, count: Int) = commonWriteShort(source, offset, count)
}

class SecondSink {
    fun writeByteArray(source: ByteArray, offset: Int, count: Int) = commonWriteByteArray(source, offset, count)
    fun writeInt(source: Int, offset: Int, count: Int) = commonWriteInt(source, offset, count)
    fun writeLong(source: Long, offset: Int, count: Int) = commonWriteLong(source, offset, count)
    fun writeShort(source: Short, offset: Int, count: Int) = commonWriteShort(source, offset, count)
}
