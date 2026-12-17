import java.io.IOException;

class Violating {
  void method1() throws IOException {
    try {
      throw new IOException();
    } catch (IOException ex) {
      throw new IOException("Error: " + ex.getMessage(), ex);
    }
  }

  void method2() throws IOException {
    try {
      throw new IOException();
    } catch (java.io.IOException ex) {
      throw new IOException(ex.getMessage());
    }
  }
}
