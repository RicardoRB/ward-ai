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

final class Settings {
  private final java.util.List<String> names = new java.util.ArrayList<>();

  private Settings inner;

  Settings named(String name) {
    return inner.named(name);
  }

  Settings remember(String name) {
    names.add(name);
    return new Settings();
  }

  Settings store(String name) {
    this.inner.names.add(name);
    return new Settings();
  }

  Settings keep(Settings other) {
    return other;
  }

  Settings with(String value) {
    return this.keep(inner);
  }

  Settings with(int value) {
    return new Settings();
  }

  void run() {
    named("a");
    remember("b");
    store("c");
    keep(inner);
    with("d");
  }
}

abstract class Shape {
  abstract Shape grow(int by);

  void run() {
    grow(1);
  }
}
