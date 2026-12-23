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

class Anonymous {
  java.io.InputStream counting(java.io.File file) throws Exception {
    java.io.InputStream counted =
            new java.io.InputStream() {
              private int position;

              @Override
              public int read() {
                return position++;
              }
            },
        opened = new java.io.FileInputStream(file);
    opened.read();
    return counted;
  }

  java.io.Reader nested() {
    java.io.Reader outer =
        new java.io.Reader() {
          @Override
          public int read(char[] target, int offset, int length) throws java.io.IOException {
            java.io.Reader inner = new java.io.FileReader("inner");
            return inner.read(target, offset, length);
          }

          @Override
          public void close() {}
        };
    return outer;
  }

  int otherScope(java.io.File file) throws Exception {
    Object holder =
        new Object() {
          void fill() {
            java.io.Reader shared = new java.io.StringReader("x");
          }
        };
    java.io.Reader shared = new java.io.FileReader(file);
    java.io.BufferedReader buffered = new java.io.BufferedReader(shared);
    return buffered.read();
  }
}
