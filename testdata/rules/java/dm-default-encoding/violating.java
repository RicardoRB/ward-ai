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
