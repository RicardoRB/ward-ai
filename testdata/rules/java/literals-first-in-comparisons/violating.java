final class Mode {
  boolean isFast(String mode) {
    return mode.equals("fast");
  }
}

final class NotConstant {
  static final String CONSTANT = "const";
  static final String COMPUTED = compute();
  private final String name = "name";
  static String mutable = "x";

  boolean check(String other) {
    return other.equals("a")
        || COMPUTED.equals("b")
        || name.equals("c")
        || mutable.equals("d")
        || getName().equals("e");
  }

  static String compute() {
    return null;
  }
}

class Shadowed {
  private static final String NAME = "name";
  private static String changing = "a";
  private Shadowed other;

  boolean param(String NAME) {
    return NAME.equals("literal"); // hit
  }

  boolean local() {
    String NAME = read();
    return NAME.equals("literal"); // hit
  }

  boolean foreign() {
    return Elsewhere.NAME.equals("literal"); // hit
  }

  boolean member(Holder holder) {
    return holder.NAME.equals("literal"); // hit
  }

  boolean mutable() {
    return changing.equals("literal"); // hit
  }

  static class Inner {
    private String NAME;

    boolean own() {
      return NAME.equals("literal"); // hit
    }
  }
}
