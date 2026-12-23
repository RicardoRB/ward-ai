import java.io.FileInputStream;

class Sample {
  void quick(java.io.File file) throws Exception {
    FileInputStream in = new FileInputStream(file);
    in.close();
  }

  void guarded(java.io.File file) throws Exception {
    FileInputStream in = new FileInputStream(file);
    try {
      in.read();
    } finally {
      in.close();
    }
  }
}

class Memory {
  String direct() throws Exception {
    java.io.PrintWriter printer = new java.io.PrintWriter(new java.io.StringWriter());
    printer.print("x");
    return printer.toString();
  }

  String throughVariable() throws Exception {
    java.io.StringWriter out = new java.io.StringWriter();
    java.io.PrintWriter printer = new java.io.PrintWriter(out);
    printer.printf("%s", "x");
    return out.toString();
  }

  void throughWrapper() throws Exception {
    java.io.Writer sink = new java.io.StringWriter();
    java.io.BufferedWriter buffered = new java.io.BufferedWriter(sink);
    java.io.PrintWriter printer = new java.io.PrintWriter(buffered);
    printer.print("x");
  }

  byte[] serialize(Object value) throws Exception {
    java.io.ByteArrayOutputStream bytes = new java.io.ByteArrayOutputStream();
    java.io.ObjectOutputStream out = new java.io.ObjectOutputStream(bytes);
    out.writeObject(value);
    out.close();
    return bytes.toByteArray();
  }
}
