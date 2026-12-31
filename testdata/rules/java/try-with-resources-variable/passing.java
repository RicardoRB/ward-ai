import java.io.InputStream;

class Reader3 {
  void read(InputStream in) throws Exception {
    try (in) {
      in.read();
    }
    try (InputStream opened = open()) {
      opened.read();
    }
    // try (InputStream copy = in) in a comment
    String text = "try (InputStream copy = in)";
  }

  InputStream open() {
    return null;
  }
}

class Reopened {
  InputStream held;

  void local() throws Exception {
    InputStream opened = open();
    try (InputStream copy = opened) {
      copy.read();
    }
    opened = open();
  }

  void parameter(InputStream in) throws Exception {
    in = open();
    try (InputStream copy = in) {
      copy.read();
    }
  }

  void field() throws Exception {
    try (InputStream copy = held) {
      copy.read();
    }
  }

  InputStream open() {
    return null;
  }
}
