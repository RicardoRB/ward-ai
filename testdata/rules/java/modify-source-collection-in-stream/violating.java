import java.util.List;

class T {
    List<Integer> values;

    void f(List<Integer> list) {
        list.stream().filter(x -> x < 5).forEach(list::remove);
        list.stream().forEach(x -> list.add(x + 1));
        values.stream().map(x -> x * 2).filter(x -> x > 3).forEach(x -> values.remove(x));
    }
}

class ShadowedConcurrent {
  private final Set<Integer> seen = new CopyOnWriteArraySet<>();

  void loop(List<List<Integer>> groups) {
    for (List<Integer> seen : groups) {
      seen.stream().forEach(seen::remove); // BAD
    }
  }

  void lambda(List<List<Integer>> groups) {
    groups.forEach(seen -> seen.stream().forEach(seen::remove)); // BAD
  }

  void local() {
    Set<Integer> seen = new HashSet<>();
    seen.stream().forEach(seen::remove); // BAD
  }

  void reassigned() {
    List<Integer> items = new CopyOnWriteArrayList<>();
    items = new ArrayList<>();
    items.stream().forEach(items::remove); // BAD
  }

  void sibling(boolean flag) {
    if (flag) {
      CopyOnWriteArrayList<Integer> other = new CopyOnWriteArrayList<>();
      use(other);
    } else {
      List<Integer> other = new ArrayList<>();
      other.stream().forEach(other::remove); // BAD
    }
  }
}
