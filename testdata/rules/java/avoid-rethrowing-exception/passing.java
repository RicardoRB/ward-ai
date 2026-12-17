import java.io.IOException;

final class Reader {
  void read() throws IOException {
    try {
      load();
    } catch (IOException e) {
      throw new IllegalStateException("load failed", e);
    }
  }

  void load() throws IOException {}
  String wardText24 = "catch (Exception e) { throw e; }";
  // catch (Exception e) { throw e; }
}
