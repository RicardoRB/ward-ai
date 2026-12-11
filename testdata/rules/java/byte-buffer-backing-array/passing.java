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
}
