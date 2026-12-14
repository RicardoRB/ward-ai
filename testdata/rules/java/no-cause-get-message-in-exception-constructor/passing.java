import java.io.IOException;

class Passing {
  void method1() throws IOException {
    try {
      throw new IOException();
    } catch (IOException ex) {
      throw new IllegalStateException("Error: " + ex.getMessage(), ex);
    }
  }

  void method2() throws IOException {
    try {
      throw new IOException();
    } catch (IOException ex) {
      throw new IOException("Error processing file", ex);
    }
  }

  void method3(IOException other) throws IOException {
    try {
      throw new IOException();
    } catch (IOException ex) {
      throw new IOException(other.getMessage(), ex);
    }
  }

  void method4() throws IOException {
    try {
      throw new IOException();
    } catch (IOException | IllegalStateException ex) {
      throw new IOException(ex.getMessage(), ex);
    }
  }

  void method5(IOException ex) throws IOException {
    throw new IOException(ex.getMessage());
  }

  void method6() {
    try {
      throw new IllegalStateException();
    } catch (IllegalStateException ex) {
      throw new IllegalStateException(ex);
    }
  }
}
