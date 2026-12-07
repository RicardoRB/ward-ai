final class Box {
  private String label;

  Box(String label) {
    this.label = label;
  }

  String show() {
    return label;
  }
}

final class Entry {
  private String title;

  private Entry() {}

  static Entry of(String title) {
    Entry entry = new Entry();
    entry.title = title;
    return entry;
  }

  String title() {
    return title;
  }
}

public class Rules {
  public String decide(java.util.List<String> entries) {
    Match match = new Match();
    for (String entry : entries) {
      if (entry.startsWith("deny")) {
        match.denied = entry;
      } else {
        match.allowed = entry;
      }
    }
    return match.result() + new Sibling().fill(match);
  }

  private static class Match {
    private String denied;
    private String allowed;
    private int hits;

    String result() {
      return denied != null ? denied : allowed + hits;
    }
  }

  private static class Sibling {
    String fill(Match match) {
      match.hits++;
      return "";
    }
  }
}
