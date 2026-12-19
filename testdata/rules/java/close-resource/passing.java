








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

  void resource(java.io.File file) throws Exception {
    try (FileInputStream in = new FileInputStream(file)) {
      in.read();
    }
  }

  void plain() {
    String text = "a";
    text.length();
  }

  void shutDown() throws Exception {
    final java.util.concurrent.ExecutorService executor =
        java.util.concurrent.Executors.newFixedThreadPool(2);
    try {
      executor.submit(() -> 1).get();
    } finally {
      executor.shutdownNow();
    }
  }

  String wrapsResource(String host) throws Exception {
    try (java.net.Socket socket = new java.net.Socket(host, 80)) {
      java.io.BufferedReader reader =
          new java.io.BufferedReader(new java.io.InputStreamReader(socket.getInputStream()));
      return reader.readLine();
    }
  }

  int inMemory(byte[] data) throws Exception {
    java.io.ByteArrayOutputStream bytes = new java.io.ByteArrayOutputStream();
    bytes.write(data);
    java.io.ByteArrayInputStream in = new java.io.ByteArrayInputStream(data);
    in.read();
    java.io.StringWriter writer = new java.io.StringWriter();
    writer.write("x");
    java.io.StringReader reader = new java.io.StringReader("x");
    return reader.read() + bytes.size() + writer.toString().length();
  }

  boolean locked(java.sql.Connection conn) throws Exception {
    try (java.sql.PreparedStatement st = conn.prepareStatement("select 1")) {
      java.sql.ResultSet rs = st.executeQuery();
      return rs.next();
    }
  }

  java.util.stream.Stream<String> mapped(java.util.stream.Stream<Integer> source) {
    final java.util.stream.Stream<Integer> select = source.sorted();
    return select.map(String::valueOf);
  }

  int body(java.net.Socket socket) throws Exception {
    java.io.InputStream inputStream = socket.getInputStream();
    return inputStream.read();
  }

  private final java.util.List<AutoCloseable> closeables = new java.util.ArrayList<>();

  <T extends AutoCloseable> T track(T value) {
    closeables.add(value);
    return value;
  }

  void registered(java.util.function.Supplier<java.io.InputStream> in) throws Exception {
    java.io.InputStream stream = track(in.get());
    stream.read();
  }
}
