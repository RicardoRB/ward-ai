import com.google.common.collect.ImmutableList;

class Allowed {
  private static final ImmutableList<String> NAMES = ImmutableList.of("a", "b");

  boolean allows(String name) {
    return NAMES.contains(name);
  }
}
