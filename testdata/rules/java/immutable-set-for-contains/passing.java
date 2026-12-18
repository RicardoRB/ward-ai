import com.google.common.collect.ImmutableList;
import com.google.common.collect.ImmutableSet;

class Allowed {
  private static final ImmutableSet<String> NAMES = ImmutableSet.of("a", "b");
  private static final ImmutableList<String> ORDER = ImmutableList.of("a", "b");
  static final ImmutableList<String> OPEN = ImmutableList.of("c");

  boolean allows(String name) {
    return NAMES.contains(name);
  }

  String first() {
    return ORDER.get(0);
  }

  boolean has(String name) {
    return ORDER.contains(name);
  }
}
