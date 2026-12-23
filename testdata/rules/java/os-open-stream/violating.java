import java.io.FileInputStream;

class Sample {
  void read(java.io.File file) throws Exception {
    FileInputStream in = new FileInputStream(file);
    in.read();
  }
}

class OverAFile {
  void write(java.io.File file) throws Exception {
    java.io.PrintWriter printer = new java.io.PrintWriter(new java.io.FileWriter(file));
    printer.print("x");
  }

  void compressed() throws Exception {
    java.io.ByteArrayOutputStream bytes = new java.io.ByteArrayOutputStream();
    java.util.zip.GZIPOutputStream out = new java.util.zip.GZIPOutputStream(bytes);
    out.write(1);
  }
}
