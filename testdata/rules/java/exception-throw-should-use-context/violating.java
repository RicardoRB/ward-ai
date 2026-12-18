import java.io.IOException;

class Violating {
  void method1(String someParameter) {
    try {
      riskyOperation();
    } catch (IOException ex1) {
      throw new IllegalStateException("unable to process ", ex1.getCause());
    } catch (Exception ex2) {
      String inside = "made in the catch block";
      throw new IllegalStateException(inside);
    }
  }

  void method2() {
    try {
      riskyOperation();
    } catch (IOException problem) {
      throw new IllegalStateException();
    }
  }

  private void riskyOperation() throws IOException {}
}
