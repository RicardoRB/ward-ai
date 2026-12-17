final class Check {
  static final Check INSTANCE = new Check();
  static final String NAME = String.valueOf(1);

  Check() {
    System.out.println(NAME);
  }
}

final class Delegating {
  static final Delegating INSTANCE = new Delegating("x");
  static final String NAME = String.valueOf(1);

  Delegating() {
    System.out.println(NAME);
  }

  Delegating(String label) {
    this();
  }
}
