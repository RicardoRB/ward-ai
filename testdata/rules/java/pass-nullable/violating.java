import org.jspecify.annotations.NullMarked;
import org.jspecify.annotations.Nullable;

@NullMarked
class Calls {
  Calls(String label) {}

  void take(String value, @Nullable String other) {}

  void run(@Nullable String maybe) {
    take(null, null);
    this.take(maybe, null);
    new Calls(null);
  }
}

@NullMarked
class Remote {
  void run() {
    Helpers.send("/x", null);
  }
}

@NullMarked
class Branches {
  @org.jetbrains.annotations.Contract("!null -> !null")
  static @Nullable String keep(@Nullable String value) {
    return value;
  }

  void take(String value) {}

  void run(boolean flag) {
    take(keep(flag ? null : "a")); // hit
    take(keep((String) null)); // hit
  }
}

@NullMarked
class LateFill {
  private @Nullable String cached;

  @EnsuresNonNull("cached")
  void fill() {
    cached = "a";
  }

  void take(String value) {}

  void run() {
    take(cached); // hit
    fill();
  }
}
