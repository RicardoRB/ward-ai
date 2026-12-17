import java.io.InputStream;
import java.util.stream.Stream;

public final class Source {
  public Stream<String> stream() {
    return load().stream();
  }

  public InputStream stream(int n) {
    return open();
  }

  List<String> stream() {
    return load();
  }

  @Override
  public List<String> stream() {
    return load();
  }

  // public List<String> stream() { return load(); }
  public static final String TEXT = "public List<String> stream()";
}
