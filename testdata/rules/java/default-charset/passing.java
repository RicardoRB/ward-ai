package demo;

import java.nio.charset.StandardCharsets;

final class Encoder {
  // text.getBytes() uses the platform charset
  static final String TEXT = "text.getBytes()";

  byte[] encode(String text) {
    return text.getBytes(StandardCharsets.UTF_8);
  }

  int size(String text) {
    return text.length();
  }
}
