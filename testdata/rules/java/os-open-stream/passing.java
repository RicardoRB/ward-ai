import java.io.ByteArrayInputStream;
import java.io.FileInputStream;

class Sample {
  void closed(java.io.File file) throws Exception {
    FileInputStream in = new FileInputStream(file);
    try {
      in.read();
    } finally {
      in.close();
    }
  }

  FileInputStream handed(java.io.File file) throws Exception {
    FileInputStream in = new FileInputStream(file);
    return in;
  }

  void memory(byte[] data) throws Exception {
    ByteArrayInputStream in = new ByteArrayInputStream(data);
    in.read();
  }

  String wrapsResource(String host) throws Exception {
    try (java.net.Socket socket = new java.net.Socket(host, 80)) {
      java.io.BufferedReader reader =
          new java.io.BufferedReader(new java.io.InputStreamReader(socket.getInputStream()));
      return reader.readLine();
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

class Anonymous {
  java.io.InputStream counting() {
    java.io.InputStream counted =
        new java.io.InputStream() {
          private int position;
          private boolean done;

          @Override
          public int read(byte[] target, int offset, int length) {
            final int copied = done ? -1 : Math.min(length, 1);
            position += copied;
            return copied;
          }

          @Override
          public int read() {
            return -1;
          }
        };
    return counted;
  }
}
