import java.util.function.Supplier;

class Passing {
  private static class Used {}

  private static class Referenced {
    Referenced() {}
  }

  private enum Mode { FAST, SLOW }

  static class Open {}

  @Component
  private static class Registered {}

  Object make() {
    Supplier<Referenced> factory = Referenced::new;
    return new Used();
  }

  Mode mode() {
    return Mode.FAST;
  }

  // private static class Ghost {}
  String note = "private static class Ghost {}";
}
