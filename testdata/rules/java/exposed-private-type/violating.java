import java.util.List;

public class Registry {
  private static final class Entry {}

  public Entry first() {
    return null;
  }

  public void add(List<Entry> entries) {}

  public Entry current;
}
