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
    plus(other);
    addTo(other);
    Money kept = plus(other);
  }
}

final class Range {
  private int high;

  Range widen(int by) {
    if (by == 0) {
      return this;
    }
    return new Range();
  }

  void run() {
    widen(1);
  }
}

final class Label {
  private final String text;

  Label(String text) {
    this.text = text;
  }

  Label withText(String value) {
    java.util.Objects.requireNonNull(value);
    StringBuilder all = new StringBuilder();
    all.append(value);
    Label copy = new Label(all.toString());
    return value.isEmpty() ? new Label(text) : copy;
  }

  Label trimmed() {
    return copy();
  }

  Label withText(int value) {
    return this;
  }

  Label copy() {
    return (new Label(text));
  }

  void run() {
    withText("a");
    trimmed();
  }
}
