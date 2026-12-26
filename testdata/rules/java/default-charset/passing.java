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

final class Defaults {
  boolean before(String text) {
    byte[] expected = text.getBytes(java.nio.charset.Charset.defaultCharset());
    boolean same = java.util.Arrays.equals(expected, text.getBytes());
    expected = text.getBytes(java.nio.charset.StandardCharsets.UTF_8);
    return same;
  }

  boolean stored(String text) {
    byte[] expected = text.getBytes(java.nio.charset.Charset.defaultCharset());
    return java.util.Arrays.equals(expected, text.getBytes());
  }

  boolean inline(String text) {
    return java.util.Arrays.equals(text.getBytes(java.nio.charset.Charset.defaultCharset()), text.getBytes());
  }

  static final String NOTHING = "";

  byte[] none() {
    return NOTHING.getBytes();
  }

  byte[] literal() {
    return "".getBytes();
  }
}
