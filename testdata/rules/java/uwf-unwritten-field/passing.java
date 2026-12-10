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

class LambdaShadow {
  private Object item;

  void load(java.util.function.Supplier<Object> source, java.util.function.Consumer<java.util.function.Consumer<Object>> subscribe) {
    java.util.function.Supplier<Object> producer = () -> {
      Object item = source.get();
      return item;
    };
    subscribe.accept(result -> {
      item = result;
    });
    producer.get();
  }

  String describe() {
    return item.toString();
  }
}

class AnonymousParamShadow {
  interface Listener {
    void changed(Object view, int state);
  }

  private Object view;

  void create(Object created, java.util.List<Listener> listeners) {
    view = created;
    listeners.add(new Listener() {
      public void changed(Object view, int state) {
        view.hashCode();
      }
    });
  }

  int size() {
    return view.hashCode();
  }
}
