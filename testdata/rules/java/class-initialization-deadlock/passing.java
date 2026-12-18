class Foos {
  public static final Bar INSTANCE = new Bar();
}

class Bar extends Foos {}

class Holder {
  static final Other VALUE = new Other();

  static class Other {}

  static class Inner extends Holder {}

  final Inner field = new Inner();
}
