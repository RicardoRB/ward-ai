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

final class Plain {
  private final List<String> names = new java.util.ArrayList<>();

  void field() {
    for (String name : this.names) {
      this.names.remove(name);
    }
  }

  void parameterHidesField(List<String> names) {
    for (String name : names) {
      names.remove(name);
    }
  }
}
