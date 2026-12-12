import java.util.List;

public final class Source {
  public List<String> stream() {
    return load();
  }

  public void stream(int n) {}

  public String stream() {
    return "x";
  }
}
