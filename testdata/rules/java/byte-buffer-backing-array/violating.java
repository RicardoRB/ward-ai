package demo;

import java.nio.ByteBuffer;
import java.util.Deque;
import java.util.function.Consumer;

final class Buffers {
  byte[] raw(ByteBuffer buffer) {
    return buffer.array();
  }

  byte[] short_fill(byte[] content) {
    return ByteBuffer.allocate(content.length + 4).put(content).array();
  }

  byte[] under_fill() {
    return ByteBuffer.allocate(8).putInt(1).array();
  }

  byte[] flipped(byte[] content) {
    return ByteBuffer.allocate(content.length).put(content).flip().array();
  }

  byte[] wrapped(byte[] content) {
    return ByteBuffer.wrap(content).put((byte) 1).array();
  }

  byte[] other_length(byte[] content, byte[] other) {
    return ByteBuffer.allocate(content.length).put(other).array();
  }

  int other_limit(ByteBuffer buffer, ByteBuffer other) {
    byte[] bytes = buffer.array();
    return bytes.length + other.limit();
  }

  byte[] set_limit(ByteBuffer buffer) {
    buffer.limit(4);
    return buffer.array();
  }

  void shadowed(ByteBuffer buffer) {
    use(buffer.array());
    Consumer<ByteBuffer> each = next -> {};
    Runnable later = new Runnable() {
      public void run() {
        ByteBuffer buffer = ByteBuffer.allocate(1);
        buffer.position();
      }
    };
  }

  int other_block(boolean flag) {
    if (flag) {
      ByteBuffer scratch = ByteBuffer.allocate(16);
      use(scratch.array());
    }
    ByteBuffer scratch = ByteBuffer.allocate(16);
    return scratch.position();
  }

  void queued(ByteBuffer buffer, Deque<byte[]> queue) {
    queue.add(buffer.array());
  }

  void released_to_a_sink(ByteBuffer buffer, Sink sink) {
    sink.release(buffer.array());
  }

  void generic_sink(ByteBuffer buffer, Drain<byte[]> drain) {
    drain.release(buffer.array());
  }

  void wrapped_first(ByteBuffer buffer, Pool pool) {
    pool.release(copy(buffer.array()));
  }

  void use(byte[] bytes) {}

  byte[] copy(byte[] bytes) {
    return bytes.clone();
  }

  interface Sink {
    void release(byte[] bytes);

    String name();
  }

  interface Drain<T> {
    void release(T value);
  }

  interface Pool {
    byte[] borrow();

    void release(byte[] bytes);
  }

  static final class Trash {
    private final ByteBuffer page = ByteBuffer.allocate(64);

    void release(byte[] bytes) {}

    void drop() {
      release(page.array());
    }

    void dropThis() {
      this.release(page.array());
    }
  }

  static final class Gone {
    static void release(byte[] bytes) {}
  }

  void gone(ByteBuffer buffer) {
    Gone.release(buffer.array());
  }
}

final class Partly {
  void local(byte[] content, boolean flag) {
    ByteBuffer part = ByteBuffer.wrap(content, 1, 2);
    use(part.array());
    ByteBuffer number = ByteBuffer.allocate(8);
    number.putInt(1);
    use(number.array());
    ByteBuffer sometimes = ByteBuffer.allocate(4);
    if (flag) {
      sometimes.putInt(1);
    }
    use(sometimes.array());
    ByteBuffer advanced = ByteBuffer.wrap(content);
    advanced.get();
    use(advanced.array());
  }

  void use(byte[] bytes) {}
}

final class NotAccounted {
  byte[] absolute() {
    ByteBuffer out = ByteBuffer.allocate(8);
    out.putInt(0, 1);
    out.putInt(0, 2);
    return out.array();
  }

  byte[] sometimes(boolean full) {
    ByteBuffer out = ByteBuffer.allocate(4);
    if (full) {
      out.putInt(1);
    }
    return out.array();
  }
}
