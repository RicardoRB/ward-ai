import java.io.FileInputStream;

class Sample {
  void read(java.io.File file) throws Exception {
    FileInputStream in = new FileInputStream(file);
    in.read();
  }

  int opened(java.nio.file.Path path) throws Exception {
    java.io.InputStream stream = java.nio.file.Files.newInputStream(path);
    return stream.read();
  }

  void plainGet(java.util.function.Supplier<java.io.InputStream> in) throws Exception {
    java.io.InputStream stream = in.get();
    stream.read();
  }

  <T extends AutoCloseable> T echo(T value) {
    return value;
  }

  void echoed(java.util.function.Supplier<java.io.InputStream> in) throws Exception {
    java.io.InputStream stream = echo(in.get());
    stream.read();
  }
}
