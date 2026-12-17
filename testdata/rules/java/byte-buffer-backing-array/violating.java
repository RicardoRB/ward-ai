package demo;

import java.nio.ByteBuffer;

final class Buffers {
  byte[] raw(ByteBuffer buffer) {
    return buffer.array();
  }
}
