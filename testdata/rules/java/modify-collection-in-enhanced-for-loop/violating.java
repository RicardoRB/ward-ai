package demo;

import java.util.List;

final class Loops {
  void drop(List<String> items) {
    for (String item : items) {
      if (item.isEmpty()) {
        items.remove(item);
      }
    }
  }

  void grow(List<String> items) {
    for (String item : items) {
      items.add(item);
    }
  }
}
