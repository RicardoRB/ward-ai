package demo;

import java.nio.ByteBuffer;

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
}
