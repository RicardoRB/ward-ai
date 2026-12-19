import java.io.ByteArrayOutputStream;
import java.io.File;
import java.net.URLEncoder;
import java.util.Scanner;

final class Texts {
  String slice(byte[] bytes) throws Exception {
    return new String(bytes, 0, 2, "UTF-8");
  }

  String encode(String value) throws Exception {
    return URLEncoder.encode(value, "UTF-8");
  }

  String dump(ByteArrayOutputStream out) throws Exception {
    return out.toString("UTF-8");
  }

  Scanner scan(File file) throws Exception {
    return new Scanner(file, "UTF-8");
  }
}
