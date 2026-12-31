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

final class Computed {
  private String configured;

  byte[] a(String text, String charset) throws Exception {
    return text.getBytes(charset);
  }

  byte[] b(String text) throws Exception {
    return text.getBytes(java.nio.charset.StandardCharsets.US_ASCII.name());
  }

  byte[] c(String text) throws Exception {
    return text.getBytes(configured);
  }

  String d(byte[] bytes) throws Exception {
    String charset = "UTF-8";
    if (bytes.length > 0) {
      charset = configured;
    }
    return new String(bytes, charset);
  }
}

class NoConstant {
  byte[] a(String text) throws Exception {
    text.getBytes("x-custom");
    return text.getBytes("GBK");
  }
}
