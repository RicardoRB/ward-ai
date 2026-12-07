final class Check {
  int run(java.util.List<String> names) {
    return names.size();
  }

  String accessor(Order order) {
    final String s = order.currency();
    return s;
  }

  void effect(Counter counter) {
    counter.next();
  }

  void custom(Loud loud) {
    loud.label();
  }
}

record Order(String currency) {}

record Loud(String label) {
  public String label() {
    System.out.println(label);
    return label;
  }
}

final class Counter {
  private int count;

  int next() {
    count++;
    return count;
  }
}
