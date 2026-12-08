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
}
