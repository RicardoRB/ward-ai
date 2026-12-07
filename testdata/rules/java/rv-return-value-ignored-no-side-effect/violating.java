final class Check {
  void run(java.util.List<String> names) {
    names.size();
  }

  void accessor(Order order) {
    order.currency();
  }

  void getter(Holder holder) {
    holder.getName();
  }
}

record Order(String currency) {}

final class Holder {
  private String name;

  String getName() {
    return name;
  }
}
