import java.util.List;

public class Registry {
  private static final class Entry {}

  private Entry first() {
    return null;
  }

  private void add(List<Entry> entries) {}

  public int size() {
    return 0;
  }

  private static final class Hidden {
    public Entry leaked() {
      return null;
    }
  }
}
