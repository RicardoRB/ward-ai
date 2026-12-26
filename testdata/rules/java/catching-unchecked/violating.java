class Reader {
  int run(String text) {
    try {
      return Integer.parseInt(text);
    } catch (Exception e) {
      return 0;
    }
  }
}

class Generic {
  void nothingDeclared(Task<java.io.IOException> task) {
    try {
      task.quiet();
    } catch (Exception e) {
      return;
    }
  }

  void unchecked() {
    try {
      declared();
    } catch (Exception e) {
      return;
    }
  }

  void declared() throws IllegalStateException {}
}

interface Task<E extends Exception> {
  void run() throws E;

  default void quiet() {}
}
