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

  void method7() {
    try {
      riskyOperation();
    } catch (IOException failure) {
      throw new java.io.UncheckedIOException(failure);
    }
  }

  void method8() {
    try {
      riskyOperation();
    } catch (IOException failure) {
      throw new IllegalStateException("could not create the checkout", failure);
    }
  }

  void method9() {
    try {
      riskyOperation();
    } catch (IOException failure) {
      throw new Wrapper(failure, "first position");
    }
  }

  void method10() {
    try {
      riskyOperation();
    } catch (IOException failure) {
      throw (IllegalStateException) new IllegalStateException("later").initCause(failure);
    }
  }

  static class Wrapper extends RuntimeException {
    Wrapper(Throwable cause, String why) {
      super(why, cause);
    }
  }

  private void riskyOperation() throws IOException {}
}
