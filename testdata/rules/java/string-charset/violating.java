package demo;

import java.io.InputStream;
import java.io.InputStreamReader;

final class Texts {
  String a(byte[] bytes) throws Exception {
    return new String(bytes, "UTF-8");
  }

  byte[] b(String text) throws Exception {
    return text.getBytes("UTF-8");
  }

  InputStreamReader c(InputStream in) throws Exception {
    return new InputStreamReader(in, "UTF-8");
  }
}
