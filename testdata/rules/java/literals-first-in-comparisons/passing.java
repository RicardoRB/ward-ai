final class Mode {
  boolean isFast(String mode) {
    return "fast".equals(mode);
  }
}

final class QuotedJavaLiteralsFirstInComparisons {
  // return mode.equals("fast");
  private String quoted = "return mode.equals(\"fast\");";
}

final class BothLiterals {
  boolean same() {
    return "left".equals("right");
  }
}

final class Constants {
  static final String CONSTANT = "const";
  private final static String OTHER = "other";

  boolean both() {
    return CONSTANT.equals("literal") && Constants.OTHER.equals("literal");
  }

  final class Inner {
    boolean outer() {
      return CONSTANT.equals("literal");
    }
  }
}

interface Names {
  String FIRST = "first";

  default boolean first() {
    return FIRST.equals("first");
  }
}
