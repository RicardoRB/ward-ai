package demo;

import java.nio.ByteBuffer;

final class Buffers {
  // buffer.array() ignores the position
  static final String TEXT = "buffer.array()";

  void read(ByteBuffer buffer, byte[] target) {
    buffer.get(target);
  }

  boolean backed(ByteBuffer buffer) {
    return buffer.hasArray();
  }

  byte[] frame(byte[] content, int tag) {
    return ByteBuffer.allocate(content.length + 4)
        .put((byte) tag)
        .put((byte) 0x82)
        .putShort((short) content.length)
        .put(content)
        .array();
  }

  byte[] number(long value) {
    return ByteBuffer.allocate(8).putLong(value).array();
  }

  byte[] pair(int first, int second) {
    return ByteBuffer.allocate(8).putInt(first).putInt(second).array();
  }

  int offset_read(ByteBuffer buffer) {
    byte[] bytes = buffer.array();
    return bytes[buffer.arrayOffset()];
  }

  String limit_read(ByteBuffer buffer) {
    return new String(buffer.array(), 0, buffer.limit());
  }

  void position_read(ByteBuffer out) {
    int written = out.position();
    send(out.array(), written);
  }

  private ByteBuffer held;

  String remaining_read() {
    return new String(this.held.array(), 0, held.remaining());
  }

  Runnable later(ByteBuffer buffer) {
    int size = buffer.limit();
    return () -> send(buffer.array(), size);
  }

  void pooled(ByteBuffer buffer, Pool pool) {
    pool.release(buffer.array());
  }

  void recycled(ByteBuffer buffer, Store<byte[]> store) {
    store.recycle(buffer.array());
  }

  void send(byte[] bytes, int length) {}

  interface Pool {
    byte[] borrow();

    void release(byte[] bytes);
  }

  interface Store<T> {
    T take();

    void recycle(T value);
  }
}
