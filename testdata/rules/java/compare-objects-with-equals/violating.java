class Sample {
  boolean same(String left, String right) {
    return left == right;
  }

  int nothingCompared(Parcel first, Parcel second) {
    if (first == second) {
      return 0;
    }
    return 1;
  }

  int otherComparedLater(Parcel first, Parcel second, Parcel third) {
    if (first == second) return 0;
    return first.compareTo(third);
  }

  void thenMoved(Parcel first, Parcel second) {
    if (first == second) return;
    first.moveTo(second);
  }

  boolean orFlag(Parcel first, Parcel second, boolean flag) {
    return first == second || flag;
  }

  boolean comparedBefore(Parcel first, Parcel second) {
    return first.equals(second) || first == second;
  }

  boolean identityDecides(Parcel first, Parcel second) {
    if (first != second) return false;
    return first.equals(second);
  }

  boolean reassignedBetween(Parcel first, Parcel second) {
    if (first == second) return true;
    second = new Parcel();
    return first.equals(second);
  }

  boolean notAFixedSentinel(Parcel parcel) {
    return parcel == Parcel.current;
  }

  boolean cachedNumber(Integer count) {
    return count == LIMIT;
  }

  boolean literalField(String code) {
    return code == DEFAULT_CODE;
  }

  boolean otherCall(Parcel parcel, Parcel other) {
    Parcel rewritten = rewrite(other);
    return rewritten == parcel;
  }

  boolean plainObjects(Object first, Object second) {
    return first == second;
  }

  boolean textViews(CharSequence first, CharSequence second) {
    return first == second;
  }

  boolean equalByValue(Tag first, Tag second) {
    return first == second;
  }

  boolean generated(Label first, Label second) {
    return first == second;
  }

  boolean declaresEquals(java.util.List<String> first, java.util.List<String> second) {
    return first == second;
  }

  boolean bothPresent(Parcel first, Parcel second) {
    if (first != null && second != null) return first == second;
    return false;
  }

  Object handler() {
    java.lang.reflect.InvocationHandler handler = (proxy, method, args) -> method == args[0];
    return handler;
  }

  boolean otherListener(Parcel parcel) {
    java.util.function.BiPredicate<Parcel, Parcel> test = (one, two) -> one == parcel;
    return test.test(parcel, parcel);
  }

  private static final Integer LIMIT = 1000;
  private static final String DEFAULT_CODE = "A";

  Parcel rewrite(Parcel parcel) {
    return parcel;
  }
}

class Parcel implements Comparable<Parcel> {
  static Parcel current = new Parcel();
  int size;

  @Override
  public boolean equals(Object other) {
    return other instanceof Parcel parcel && parcel.size == size;
  }

  @Override
  public int hashCode() {
    return size;
  }

  @Override
  public int compareTo(Parcel other) {
    return Integer.compare(size, other.size);
  }

  void moveTo(Parcel other) {
    other.size = size;
  }
}

record Tag(String name) {}

@lombok.Data
class Label {
  String name;
}

class Matching {
  boolean built(Parcel first, Parcel second) {
    if (first == second) return true;
    return new Matcher().add(first, first).matches();
  }
}

class Matcher {
  Matcher add(Parcel first, Parcel second) {
    return this;
  }

  boolean matches() {
    return true;
  }
}

class Shadowing {
  private static final Parcel END = new Parcel();

  boolean done(Parcel parcel, Parcel END) {
    return parcel == END;
  }
}

class Tickets {
  private final Object lock = new Object();
  private Object latest = new Object();

  boolean reassigned(Object given) {
    Object token = new Object();
    token = given;
    return given == token;
  }

  boolean newText(Object given) {
    Object word = new String("a");
    return given == word;
  }

  boolean newParcel(Object given) {
    Object wanted = new Parcel();
    return given == wanted;
  }

  boolean shadowed(Object lock, Object given) {
    return given == lock;
  }

  boolean changing(Object given) {
    return given == latest;
  }

  boolean zero(java.math.BigDecimal amount) {
    return amount == java.math.BigDecimal.ZERO;
  }

  boolean earliest(java.time.LocalDate day) {
    return day == java.time.LocalDate.MIN;
  }
}
