import java.util.ArrayList;
import java.util.List;

final class Helpers {
  int total(int[] values) {
    int sum = 0;
    for (int i = 0; i < values.length; i++) {
      sum += values[i];
    }
    return sum;
  }
}

final class Reading {
  void harmless(List<Item> list) {
    for (int i = 0; i < list.size(); i++) {
      Item item = list.get(i);
      item.touch();
    }
  }

  void copied(List<Item> list, List<Item> target) {
    for (int i = 0; i < list.size(); i++) {
      target.add(list.get(i));
    }
  }

  void forgotten(List<Item> list, java.util.Set<Item> seen) {
    for (int i = 0; i < list.size(); i++) {
      seen.remove(list.get(i));
    }
  }

  void detached(List<Item> source) {
    List<Item> list = new ArrayList<>(source);
    for (int i = 0; i < list.size(); i++) {
      list.get(i).remove();
    }
  }

  void sized(List<Item> list) {
    for (int i = 0; i < list.size(); i++) {
      list.get(i).touch();
      list.contains(null);
    }
  }

  void passedArray(Item[] array) {
    for (int i = 0; i < array.length; i++) {
      take(array[i], array);
    }
  }

  void take(Item item, Item[] all) {}

  void printed(List<Item> list) {
    for (int i = 0; i < list.size(); i++) {
      list.get(i).touch();
      System.out.println(list);
    }
  }
}

class Item {
  void remove() {}

  void touch() {}
}
