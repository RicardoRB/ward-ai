import java.io.InputStream;
import java.io.InputStreamReader;
import java.io.Reader;
import java.nio.charset.StandardCharsets;
import java.util.zip.GZIPInputStream;

final class Encodings {
  byte[] encode(String text) {
    return text.getBytes(StandardCharsets.UTF_8);
  }

  Reader reader(InputStream input) throws java.io.IOException {
    return new InputStreamReader(new GZIPInputStream(input), StandardCharsets.UTF_8);
  }
}

interface Upload {
  byte[] getBytes();
}

final class Sizes {
  int size(Upload upload) {
    return upload.getBytes().length;
  }
}

final class Strings {
  String named(byte[] data) throws Exception {
    return new String(data, "UTF-8");
  }

  String explicit(byte[] data) {
    return new String(data, StandardCharsets.UTF_8);
  }

  String slice(byte[] data) {
    return new String(data, 1, 2, StandardCharsets.UTF_8);
  }

  String fromChars(char[] chars) {
    return new String(chars);
  }

  String copy(String other) {
    return new String(other);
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

  boolean decoded(byte[] data) {
    return new String(data, java.nio.charset.Charset.defaultCharset()).equals(new String(data));
  }

  boolean receiving(byte[] data) {
    return new String(data).equals(new String(data, java.nio.charset.Charset.defaultCharset()));
  }

  static final String NOTHING = "";

  byte[] none() {
    return NOTHING.getBytes();
  }

  byte[] literal() {
    return "".getBytes();
  }
}
