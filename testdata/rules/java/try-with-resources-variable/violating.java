import java.io.InputStream;

class Reader3 {
  void read(InputStream in) throws Exception {
    try (InputStream copy = in) {
      copy.read();
    }
  }
}
