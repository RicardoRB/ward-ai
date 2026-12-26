import java.io.InputStream;
import java.io.InputStreamReader;
import java.util.zip.GZIPInputStream;

final class Encodings {
  byte[] encode(String text) {
    return text.getBytes();
  }

  Object reader(InputStream input) throws Exception {
    return new InputStreamReader(new GZIPInputStream(input));
  }

  String decode(byte[] data) {
    return new String(data);
  }

  String part(byte[] data) {
    return new String(data, 1, 2);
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

  boolean decoded(byte[] data) {
    return new String(data, java.nio.charset.StandardCharsets.UTF_8).equals(new String(data));
  }

  static final String UNIT = "\u20ac";

  byte[] some() {
    return UNIT.getBytes();
  }
}
