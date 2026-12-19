import java.io.ByteArrayOutputStream;
import java.io.File;
import java.net.URLEncoder;
import java.nio.charset.StandardCharsets;
import java.util.Scanner;

final class Texts {
  String slice(byte[] bytes) {
    return new String(bytes, 0, 2, StandardCharsets.UTF_8);
  }

  String encode(String value) {
    return URLEncoder.encode(value, StandardCharsets.UTF_8);
  }

  String dump(ByteArrayOutputStream out) {
    return out.toString(StandardCharsets.UTF_8);
  }

  Scanner scan(File file) throws Exception {
    return new Scanner(file, StandardCharsets.UTF_8);
  }

  byte[] bytes(String text) throws Exception {
    return text.getBytes("UTF-8");
  }

  String own(Codec codec, String value) {
    return codec.encode(value, "UTF-8");
  }

  static final class Codec {
    String encode(String value, String name) {
      return value + name;
    }
  }
}
