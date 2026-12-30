import java.io.FileInputStream; import static org.mockito.Mockito.mock;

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

class NotLent {
  private java.io.Writer writer;

  java.io.InputStream open(String name) throws Exception {
    return new java.io.FileInputStream(name);
  }

  java.io.Writer either(boolean fresh) throws Exception {
    if (fresh) {
      return new java.io.FileWriter("log");
    }
    return writer;
  }

  java.io.Writer local() throws Exception {
    java.io.Writer made = new java.io.FileWriter("log");
    return made;
  }

  void opened(String name) throws Exception {
    java.io.FileInputStream cast = (java.io.FileInputStream) open(name);
    cast.read();
    java.io.InputStream fresh = open(name);
    fresh.read();
    java.io.Writer maybe = either(true);
    maybe.write(1);
    java.io.Writer fromLocal = local();
    fromLocal.write(1);
  }
}

class Scanner2 implements AutoCloseable {
  private java.io.Reader source;
  private java.io.Writer log;

  Scanner2(java.io.Reader source) {
    java.util.Objects.requireNonNull(source);
    this.source = source;
  }

  Scanner2(String text) {
    this(new java.io.StringReader(text));
  }

  Scanner2(int number) throws Exception {
    this(new java.io.FileReader("numbers"));
  }

  Scanner2(String text, boolean logged) throws Exception {
    this(new java.io.StringReader(text));
    log = new java.io.FileWriter("log");
  }

  Scanner2(String text, String name) throws Exception {
    source = new java.io.StringReader(text);
    log = new java.io.FileWriter(name);
  }

  public void close() throws java.io.IOException {
    source.close();
  }

  static Scanner2 of(java.io.Reader source) {
    return new Scanner2(source);
  }

  static Scanner2 from(String name) throws Exception {
    if (name.isEmpty()) {
      return new Scanner2(name);
    }
    return new Scanner2(new java.io.FileReader(name));
  }
}

class Factories {
  static java.io.Reader same(Object source) {
    return (java.io.Reader) source;
  }

  static java.io.InputStream inflated(java.io.InputStream source) throws Exception {
    return new java.util.zip.GZIPInputStream(source);
  }

  void overFiles(String name, byte[] data) throws Exception {
    Scanner2 given = new Scanner2(new java.io.FileReader(name));
    given.toString();
    Scanner2 opening = new Scanner2(1);
    opening.toString();
    Scanner2 logging = new Scanner2(name, true);
    logging.toString();
    Scanner2 both = new Scanner2(name, name);
    both.toString();
    Scanner2 wrapped = Scanner2.of(new java.io.FileReader(name));
    wrapped.toString();
    Scanner2 either = Scanner2.from(name);
    either.toString();
    java.io.Reader same = same(new java.io.FileReader(name));
    same.read();
    java.io.InputStream inflated = inflated(new java.io.ByteArrayInputStream(data));
    inflated.read();
  }
}

class NotKept {
  private State state;

  static class State {
    java.io.Writer client;

    State() throws Exception {
      client = new java.io.FileWriter("log");
    }
  }

  private java.io.Writer unkept() throws Exception {
    State found = new State();
    return found.client;
  }

  private java.io.Writer sometimes(boolean fresh) throws Exception {
    State found = state;
    if (fresh) {
      found = new State();
    }
    return found.client;
  }

  java.io.Writer through() throws Exception {
    return unkept();
  }

  void use() throws Exception {
    java.io.Writer first = through();
    first.write(1);
    java.io.Writer second = sometimes(true);
    second.write(1);
  }
}

class Replaced {
  int read(java.io.Reader source) throws Exception {
    source = new java.io.FileReader("log");
    java.io.Reader own = source;
    return own.read();
  }
}

class OpenFileStreams {
  long lines(java.nio.file.Path path) throws Exception {
    java.util.stream.Stream<String> lines = java.nio.file.Files.lines(path);
    return lines.map(String::trim).count();
  }

  void trees(java.nio.file.Path path) throws Exception {
    java.util.stream.Stream<java.nio.file.Path> listed = java.nio.file.Files.list(path);
    listed.forEach(System.out::println);
    java.util.stream.Stream<java.nio.file.Path> walked = java.nio.file.Files.walk(path);
    walked.forEach(System.out::println);
    java.util.stream.Stream<java.nio.file.Path> found =
        java.nio.file.Files.find(path, 1, (p, a) -> true);
    found.forEach(System.out::println);
    java.nio.file.DirectoryStream<java.nio.file.Path> entries =
        java.nio.file.Files.newDirectoryStream(path);
    entries.forEach(System.out::println);
  }
}

class OwnMock {
  java.io.FileInputStream mock(String name) throws Exception {
    return new java.io.FileInputStream(name);
  }

  void read(String name) throws Exception {
    java.io.FileInputStream in = mock(name);
    in.read();
  }
}
