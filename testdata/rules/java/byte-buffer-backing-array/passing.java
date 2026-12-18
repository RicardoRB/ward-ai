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
}
