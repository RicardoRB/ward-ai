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

class Generic {
  void ofTheClass(Task<? extends Exception> task) {
    try {
      task.run();
    } catch (Exception e) {
      return;
    }
  }

  void ofTheMethod() {
    try {
      thrown(java.io.IOException.class);
    } catch (Exception e) {
      return;
    }
  }

  void created() {
    try {
      new Opened<java.io.IOException>(1);
    } catch (Exception e) {
      return;
    }
  }

  <X extends Exception> void thrown(Class<X> type) throws X {}
}

interface Task<E extends Exception> {
  void run() throws E;
}

class Opened<E extends Exception> {
  Opened(int size) throws E {}
}
