import java.io.IOException;

class Reader {
  int run(String text) {
    try {
      return Integer.parseInt(text);
    } catch (NumberFormatException e) {
      return 0;
    }
  }

  void read(java.io.InputStream in) {
    try {
      in.read();
    } catch (Exception e) {
      throw new IllegalStateException(e);
    }
  }

  void unknown() {
    try {
      Missing.call();
    } catch (Exception e) {
      return;
    }
  }
}
