package demo;

final class Encoder {
  byte[] encode(String text) {
    return text.getBytes();
  }
}

final class Compared {
  boolean other(String text) {
    byte[] expected = text.getBytes(java.nio.charset.StandardCharsets.UTF_8);
    return java.util.Arrays.equals(expected, text.getBytes());
  }

  byte[] unrelated(String text) {
    System.out.println(java.nio.charset.Charset.defaultCharset());
    return text.getBytes();
  }

  boolean names(String text) {
    return java.util.Arrays.equals(java.nio.charset.Charset.defaultCharset().name().toCharArray(), text.getBytes());
  }

  boolean reassigned(String text) {
    byte[] expected = text.getBytes(java.nio.charset.Charset.defaultCharset());
    expected = text.getBytes(java.nio.charset.StandardCharsets.UTF_8);
    return java.util.Arrays.equals(expected, text.getBytes());
  }

  static final String UNIT = "\u20ac";

  byte[] some() {
    return UNIT.getBytes();
  }
}
