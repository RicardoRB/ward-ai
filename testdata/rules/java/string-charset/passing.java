package demo;

import java.nio.charset.StandardCharsets;

final class Texts {
  // text.getBytes("UTF-8") spells the charset as text
  static final String TEXT = "text.getBytes(\"UTF-8\")";

  String a(byte[] bytes) {
    return new String(bytes, StandardCharsets.UTF_8);
  }

  byte[] b(String text) {
    return text.getBytes(StandardCharsets.UTF_8);
  }

  String c(String other) {
    return new String(other);
  }
}
