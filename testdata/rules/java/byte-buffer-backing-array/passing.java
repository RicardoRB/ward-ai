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

  static final class Pages {
    private final ByteBuffer page = ByteBuffer.allocate(64);

    byte[] borrow() {
      return new byte[64];
    }

    void release(byte[] bytes) {}

    void drop() {
      release(page.array());
    }

    void dropThis() {
      this.release(page.array());
    }

    class Cursor {
      void close(ByteBuffer buffer) {
        release(buffer.array());
      }
    }
  }

  static final class Shared {
    static byte[] take() {
      return new byte[64];
    }

    static void release(byte[] bytes) {}
  }

  void shared(ByteBuffer buffer) {
    Shared.release(buffer.array());
  }
}

final class Local {
  void local(byte[] content) {
    ByteBuffer whole = ByteBuffer.wrap(content);
    use(whole.array());
    ByteBuffer number = ByteBuffer.allocate(8);
    number.putLong(1L);
    use(number.array());
    var pair = ByteBuffer.allocate(6);
    pair.putInt(1).putShort((short) 2);
    byte[] bytes = pair.array();
  }

  void use(byte[] bytes) {}
}
