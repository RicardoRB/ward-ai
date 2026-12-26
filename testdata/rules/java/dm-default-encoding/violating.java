import java.io.FileReader;

final class Check {
  byte[] bytes(String text) {
    return text.getBytes();
  }

  String decode(byte[] bytes) {
    return new String(bytes);
  }

  String part(byte[] bytes) {
    return new String(bytes, 1, 2);
  }

  String decodeValue(String value) {
    return new String(java.util.Base64.getDecoder().decode(value));
  }

  Object reader(String path) throws Exception {
    return new FileReader(path);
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

  boolean decoded(byte[] bytes) {
    return new String(bytes, java.nio.charset.StandardCharsets.UTF_8).equals(new String(bytes));
  }

  static final String UNIT = "\u20ac";

  byte[] some() {
    return UNIT.getBytes();
  }
}
