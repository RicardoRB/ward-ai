final class Check {
  static final String NAME = String.valueOf(1);
  static final Check INSTANCE = new Check();
}

final class Constants {
  static final Constants INSTANCE = new Constants();
  static final int SIZE = 10;
  static final String LABEL = "label";
}

final class Quiet {
  static final Quiet NONE = new Quiet();
  static final java.util.logging.Logger LOG = java.util.logging.Logger.getLogger("quiet");

  Quiet() {}
}

final class OtherConstructor {
  static final OtherConstructor SECURE = new OtherConstructor(java.util.Random::new);
  static final java.util.function.Supplier<java.util.Random> STRONG = () -> new java.util.Random(1);

  OtherConstructor() {
    this(STRONG);
  }

  private OtherConstructor(java.util.function.Supplier<java.util.Random> random) {}
}

final class StaticBlockOnly {
  static final StaticBlockOnly EMPTY = new StaticBlockOnly();
  static final java.util.Map<String, StaticBlockOnly> COMMON = new java.util.HashMap<>();

  static {
    COMMON.put("empty", EMPTY);
  }

  StaticBlockOnly() {}
}
