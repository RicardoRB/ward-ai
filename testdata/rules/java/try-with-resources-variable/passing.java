import java.io.InputStream;

class Reader3 {
  void read(InputStream in) throws Exception {
    try (in) {
      in.read();
    }
    try (InputStream opened = open()) {
      opened.read();
    }
    // try (InputStream copy = in) in a comment
    String text = "try (InputStream copy = in)";
  }

  InputStream open() {
    return null;
  }
}
