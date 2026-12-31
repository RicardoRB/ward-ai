import java.io.InputStream;

class Reader3 {
  void read(InputStream in) throws Exception {
    try (InputStream copy = in) {
      copy.read();
    }
  }
}

class Named {
  private final InputStream held = null;

  void both() throws Exception {
    InputStream opened = held;
    try (InputStream copy = opened) {
      copy.read();
    }
    try (InputStream copy = held) {
      copy.read();
    }
  }
}

class ParameterKept {
  void f(AutoCloseable in) throws Exception {
    Object o =
        new Object() {
          AutoCloseable in;

          void set() {
            in = null;
          }
        };
    try (AutoCloseable copy = in) { // BAD
      use(copy);
    }
  }
}
