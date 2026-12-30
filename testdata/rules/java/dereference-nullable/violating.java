import org.jspecify.annotations.NullMarked;
import org.jspecify.annotations.Nullable;

@NullMarked
class Deref {
  private @Nullable String cached;

  int first(@Nullable String name) {
    return name.length();
  }

  int second() {
    return cached.length();
  }

  @Nullable String find() {
    return null;
  }

  int third() {
    return find().length();
  }
}

@NullMarked
class Unchecked {
  private @Nullable Unchecked next;

  @Nullable Unchecked next() {
    return (Unchecked) next;
  }

  int depth() {
    return next().depth() + 1;
  }
}

@NullMarked
class NullableArray {
  int ofParameter(String @Nullable [] values) {
    return values.length;
  }

  int ofValue(@Nullable String value) {
    return value.length();
  }
}

@NullMarked
class SilentContract {
  @Contract("_ -> false")
  static boolean always(@Nullable String value) {
    return false;
  }

  int unrelated(@Nullable String value) {
    if (always(value)) {
      return 1;
    }
    return value.length();
  }
}

@interface Contract {
  String value();
}

@NullMarked
class Uncalled {
  private @Nullable String item;

  @EnsuresNonNull("item")
  void init() {
    item = "a";
  }

  int without() {
    return item.length();
  }
}

@NullMarked
class Unasked {
  private @Nullable String name;

  @EnsuresNonNullIf("name")
  boolean ready() {
    return name != null;
  }

  int size() {
    ready();
    return name.length();
  }
}

@NullMarked
class Ensuring {
  private @Nullable String cached;

  @EnsuresNonNull("cached")
  void fill() {
    cached = "a";
  }

  @EnsuresNonNullIf("cached")
  boolean filled() {
    return cached != null;
  }

  int afterUse() {
    int n = cached.length(); // hit
    fill();
    return n;
  }

  int onOneBranch(boolean flag) {
    if (flag) {
      fill();
    }
    return cached.length(); // hit
  }

  int otherBranch() {
    if (filled()) {
      return 0;
    } else {
      return cached.length(); // hit
    }
  }

  int caught() {
    try {
      fill();
    } catch (RuntimeException e) {
      return 0;
    }
    return cached.length();
  }

  int swallowed() {
    try {
      fill();
    } catch (RuntimeException e) {
    }
    return cached.length(); // hit
  }
}
