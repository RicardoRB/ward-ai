import java.io.IOException;

class Checker {
  private void read(java.io.InputStream in) throws IOException {
    in.read();
  }

  void open() throws IOException {
    int x = 1;
  }

  private void fail() throws IOException {
    throw new IOException("no");
  }

  private void unknown() throws IOException {
    Missing.call();
  }

  private void plain() throws RuntimeException {
    int x = 1;
  }
}

class Referenced {
  private String convert(String input) throws Exception {
    return input;
  }

  Object use() {
    return Failable.function(this::convert);
  }
}

class Generic {
  private void forward(Task<Exception> task) throws IOException {
    task.run();
  }

  interface Task<E extends Exception> {
    void run() throws E;
  }
}
