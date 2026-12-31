








import java.io.InputStream;
import static org.mockito.Mockito.mock;
import org.mockito.Mockito;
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

class Lender {
  private java.io.Writer writer;
  private State state;

  static class State {
    java.io.Writer client;
  }

  java.io.Writer writer() {
    return writer;
  }

  java.io.Writer lazy() throws Exception {
    if (writer == null) {
      writer = new java.io.FileWriter("log");
    }
    return this.writer;
  }

  java.io.Writer client() {
    return state.client;
  }

  private static State shared;

  java.io.Writer cached(boolean own) throws Exception {
    if (own) {
      return kept();
    }
    return sharedClient();
  }

  private java.io.Writer kept() throws Exception {
    State found = (State) state;
    if (found == null) {
      found = new State();
      this.state = found;
    }
    return found.client;
  }

  private static java.io.Writer sharedClient() {
    State found = shared;
    return found.client;
  }

  void castOfParameter(Object source) throws Exception {
    java.io.Reader reader = (java.io.Reader) source;
    reader.read();
  }

  void parameterAndField(java.io.InputStream source) throws Exception {
    java.io.InputStream in = source;
    in.read();
    java.io.Writer own = (this.writer);
    own.write(1);
  }

  void getters(Owners owners) throws Exception {
    java.io.Writer first = writer();
    first.write(1);
    java.io.Writer second = lazy();
    second.write(1);
    java.io.Writer third = client();
    third.write(1);
    java.io.Writer fifth = cached(true);
    fifth.write(1);
    java.io.Writer fourth = (java.io.BufferedWriter) owners.out();
    fourth.write(1);
  }
}

class Owners {
  private final java.io.BufferedWriter out;

  Owners(java.io.BufferedWriter out) {
    this.out = out;
  }

  java.io.Writer out() {
    return this.out;
  }
}

class Scanner2 implements AutoCloseable {
  private java.io.Reader source;

  Scanner2(java.io.Reader source) {
    java.util.Objects.requireNonNull(source);
    this.source = source;
  }

  Scanner2(String text) {
    this(new java.io.StringReader(text));
  }

  public void close() throws java.io.IOException {
    source.close();
  }

  static Scanner2 of(java.io.Reader source) {
    return new Scanner2(source);
  }

  static Scanner2 over(String text) {
    return new Scanner2(text);
  }
}

class Text extends java.io.FilterReader {
  Text(String text) {
    super(new java.io.StringReader(text));
  }
}

class Queue2 implements AutoCloseable {
  private Scanner2 reader;

  Queue2(String text) {
    reader = new Scanner2(text);
  }

  public void close() throws Exception {
    reader.close();
  }
}

class Factories {
  static java.io.Reader same(Object source) {
    return (java.io.Reader) source;
  }

  static java.io.BufferedReader buffered(java.io.Reader source) {
    return new java.io.BufferedReader(source);
  }

  static java.io.LineNumberReader numbered(java.io.Reader source, int size) {
    return new java.io.LineNumberReader(new java.io.BufferedReader(source), size);
  }

  static java.io.LineNumberReader numbered(java.io.Reader source) {
    return numbered(source, 16);
  }

  void overMemory(String text) throws Exception {
    Scanner2 scanner = new Scanner2(text);
    scanner.toString();
    Scanner2 made = Scanner2.over(text);
    made.toString();
    Scanner2 wrapped = Scanner2.of(new java.io.StringReader(text));
    wrapped.toString();
    Text reader = new Text(text);
    reader.read();
    Queue2 queue = new Queue2(text);
    queue.toString();
    java.io.Reader same = same(new java.io.StringReader(text));
    same.read();
    java.io.BufferedReader buffered = buffered(new java.io.StringReader(text));
    buffered.read();
    java.io.LineNumberReader numbered = Factories.numbered(new java.io.StringReader(text));
    numbered.read();
  }
}

class FileStreams {
  long closed(java.nio.file.Path path) throws Exception {
    try (java.util.stream.Stream<String> lines = java.nio.file.Files.lines(path)) {
      return lines.count();
    }
  }

  void finished(java.nio.file.Path path) throws Exception {
    java.util.stream.Stream<java.nio.file.Path> found = java.nio.file.Files.list(path);
    try {
      found.forEach(System.out::println);
    } finally {
      found.close();
    }
  }

  java.util.stream.Stream<String> handed(java.nio.file.Path path) throws Exception {
    java.util.stream.Stream<String> lines = java.nio.file.Files.lines(path);
    return lines.map(String::trim).filter(line -> !line.isEmpty());
  }

  long memory(java.util.List<String> names) {
    java.util.stream.Stream<String> all = names.stream();
    return all.count();
  }
}

class Mocks {
  void use() throws Exception {
    InputStream in = Mockito.mock(InputStream.class);
    in.read();
    InputStream other = mock(InputStream.class);
    other.read();
  }
}
