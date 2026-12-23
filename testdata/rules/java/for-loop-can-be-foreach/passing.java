import java.util.ArrayList;
import java.util.List;

final class Helpers {
  int total(int[] values) {
    int sum = 0;
    for (int i = 0; i < values.length; i++) {
      sum += values[i] * i;
    }
    return sum;
  }

  int compact(char[] chars, char remove) {
    int kept = 0;
    for (int i = 0; i < chars.length; i++) {
      if (chars[i] != remove) {
        chars[kept++] = chars[i];
      }
    }
    return kept;
  }
}

final class Changing {
  private List<Item> items;

  void grows(List<Item> list) {
    for (int i = 0; i < list.size(); i++) {
      if (list.get(i).dirty()) {
        list.add(new Item());
      }
    }
  }

  void shrinks(List<Item> list) {
    for (int i = 0; i < list.size(); i++) {
      if (list.get(i).dirty()) {
        list.removeIf(Item::dirty);
      }
    }
  }

  void replaced() {
    for (int i = 0; i < items.size(); i++) {
      if (items.get(i).dirty()) {
        items = new ArrayList<>();
      }
    }
  }

  void handedOn(List<Item> list) {
    for (int i = 0; i < list.size(); i++) {
      prune(list.get(i), list);
    }
  }

  void sorted(List<Item> list) {
    for (int i = 0; i < list.size(); i++) {
      if (list.get(i).dirty()) {
        java.util.Collections.shuffle(list);
      }
    }
  }

  void aliased(List<Item> list) {
    for (int i = 0; i < list.size(); i++) {
      List<Item> same = list;
      if (list.get(i).dirty()) {
        same.clear();
      }
    }
  }

  void leaves(List<Item> list) {
    for (int i = 0; i < list.size(); i++) {
      Item item = list.get(i);
      item.remove();
    }
  }

  void taken(List<Item> list, Item parent) {
    for (int i = 0; i < list.size(); i++) {
      parent.removeChild(list.get(i));
    }
  }

  void prune(Item item, List<Item> list) {}
}

class Item {
  boolean dirty() {
    return false;
  }

  void remove() {}

  void removeChild(Item child) {}

  void touch() {}
}
