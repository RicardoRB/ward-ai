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

final class Constants {
  private static final String CHARSET = "UTF-8";

  byte[] a(String text) throws Exception {
    return text.getBytes(CHARSET);
  }

  String b(byte[] bytes) throws Exception {
    String charset = "UTF-8";
    return new String(bytes, charset);
  }

  byte[] c(String text) throws Exception {
    return text.getBytes("UTF" + "-8");
  }
}

class Typo {
  byte[] a(String text) throws Exception {
    return text.getBytes("UFT-8");
  }
}
