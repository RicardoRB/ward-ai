void process() {}

void calculate() {}

int first;

String name = "compact";

@SafeVarargs
final <T> void kept(T... items) {}

@SafeVarargs
private static final <T> void keptAll(T... items) {}

void main() {
  System.out.println("hi");
}

public String toString() {
  return "compact";
}

public int hashCode() {
  return 1;
}

public boolean equals(Object other) {
  return this == other;
}

protected Object clone() {
  return this;
}
