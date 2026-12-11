package demo;

import java.util.ArrayList;
import java.util.List;

final class Loops {
  // for (String item : items) items.remove(item);
  static final String TEXT = "items.remove(item)";

  void first(List<String> items) {
    for (String item : items) {
      if (item.isEmpty()) {
        items.remove(item);
        break;
      }
    }
  }

  void copy(List<String> items) {
    for (String item : new ArrayList<>(items)) {
      items.remove(item);
    }
  }

  void other(List<String> items, List<String> kept) {
    for (String item : items) {
      kept.add(item);
    }
  }
}
