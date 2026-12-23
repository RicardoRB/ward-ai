class Money {
  private int cents;

  Money plus(Money other) {
    return new Money();
  }

  Money addTo(Money other) {
    this.cents = other.cents;
    return this;
  }

  void run(Money other) {
    Money first = plus(other);
    addTo(other);
    Money kept = plus(other);
  }
}

final class Entries {
  private final StringBuilder text = new StringBuilder();

  private final java.util.List<String> values = new java.util.ArrayList<>();

  Entries and(String value) {
    this.text.append(value);
    return this;
  }

  Entries add(String value) {
    if (value != null) {
      values.add(value);
    }
    return this;
  }

  void run() {
    and("a");
    add("b");
  }
}
