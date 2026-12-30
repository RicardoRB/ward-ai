import org.jspecify.annotations.NullMarked;
import org.jspecify.annotations.Nullable;

@NullMarked
class Deref {
  private @Nullable String cached;

  int first(@Nullable String name) {
    if (name == null) {
      return 0;
    }
    return name.length();
  }

  int second(String name) {
    return name.length();
  }

  @Nullable String find() {
    return null;
  }

  int third() {
    final String found = find();
    return found == null ? 0 : found.length();
  }
}

@NullMarked
class Shadow {
  private @Nullable String name;

  int fromLocal(@Nullable String other) {
    String name = other != null ? other : "x";
    return name.length();
  }
}

@NullMarked
class Guarded {
  private @Nullable String text;

  int length() {
    if (StringUtils.hasText(text)) {
      return text.length();
    }
    return 0;
  }
}

final class StringUtils {
  private StringUtils() {}

  static boolean hasText(@Nullable String value) {
    return value != null && !value.isBlank();
  }
}

@NullMarked
class CallGuarded {
  @Nullable String find() {
    return null;
  }

  int early() {
    if (find() == null) {
      return 0;
    }
    return find().length();
  }

  int inside() {
    if (find() != null) {
      return find().length();
    }
    return 0;
  }
}

@NullMarked
class Sized {
  @Nullable String first() {
    return null;
  }

  int size() {
    return 0;
  }

  int guardedBySize() {
    if (size() > 0) {
      return first().length();
    }
    return 0;
  }
}

@NullMarked
class Linked {
  private @Nullable Linked next;

  @Nullable Linked next() {
    return (Linked) next;
  }

  int depth() {
    if (next == null) {
      return 0;
    }
    return next().depth() + 1;
  }
}

@NullMarked
class Elements {
  private @Nullable String[] names;

  int ofParameter(@Nullable String[] values) {
    return values.length;
  }

  int ofVarargs(@Nullable String... values) {
    return values.length;
  }

  int ofField() {
    return names.length;
  }

  @Nullable String[] find() {
    return names;
  }

  int ofResult() {
    return find().length;
  }
}

@NullMarked
class Contracted {
  private @Nullable String text;

  @Contract("null -> false")
  static boolean present(@Nullable String value) {
    return value != null;
  }

  @org.springframework.lang.Contract("_, null -> false")
  static boolean second(int index, @Nullable String value) {
    return value != null;
  }

  int inIf() {
    if (present(this.text)) {
      return this.text.length();
    }
    return 0;
  }

  int inAssertion(@Nullable String value) {
    check(present(value));
    return value.length();
  }

  int atSecondPosition(@Nullable String value) {
    if (second(1, value)) {
      return value.length();
    }
    return 0;
  }

  static void check(boolean condition) {
    if (!condition) {
      throw new IllegalStateException();
    }
  }
}

@interface Contract {
  String value();
}

@NullMarked
class Ensured {
  private @Nullable String item;

  @EnsuresNonNull("item")
  void init() {
    item = "a";
  }

  int afterInit() {
    init();
    return item.length();
  }

  @RequiresNonNull("item")
  int needs() {
    return item.length();
  }
}

@NullMarked
class Conditional {
  private @Nullable String item;

  @EnsuresNonNullIf("item")
  boolean hasItem() {
    return item != null;
  }

  int guarded() {
    if (!hasItem()) {
      return 0;
    }
    return item.length();
  }
}

@NullMarked
class EnsuredOnEveryWay {
  private @Nullable String item;

  @EnsuresNonNull("item")
  void fill() {
    item = "a";
  }

  @EnsuresNonNullIf("item")
  boolean has() {
    return item != null;
  }

  int bothBranches(boolean flag) {
    if (flag) {
      fill();
    } else {
      this.fill();
    }
    return item.length();
  }

  int shortCircuit() {
    return has() && item.length() > 0 ? item.length() : 0;
  }

  int looped() {
    while (has()) {
      return item.length();
    }
    fill();
    int n = item.length();
    return n;
  }
}
