import java.io.IOException;

class Passing {
  private String name = "service";

  void method1(String someParameter) {
    try {
      riskyOperation();
    } catch (IOException ex1) {
      throw new IllegalStateException("unable to process " + someParameter, ex1);
    }
  }

  void method2() {
    int attempt = 3;
    try {
      riskyOperation();
    } catch (IOException ex) {
      throw new IllegalStateException("attempt " + attempt, ex);
    }
  }

  void method3() {
    try {
      riskyOperation();
    } catch (IOException ex) {
      throw new IllegalStateException("failed in " + name, ex);
    }
  }

  void method4() {
    try {
      riskyOperation();
    } catch (IOException ex) {
      throw new IllegalStateException("failed in " + this.name, ex);
    }
  }

  void method5() throws IOException {
    try {
      riskyOperation();
    } catch (IOException ex) {
      throw ex;
    }
  }

  void method6() {
    throw new IllegalStateException();
  }

  private void riskyOperation() throws IOException {}
}
