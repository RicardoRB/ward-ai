final class Check {
  int test() {
    String name = null;
    return name.length();
  }
}

final class Unassigned {
  int test(boolean flag) {
    String name = null;
    String other = null;
    boolean done = flag && (other = "x").isEmpty();
    return name.length();
  }
}

final class NotRequired {
  int withoutCheck() {
    Exception refused = null;
    try {
      java.util.Objects.hash(1);
    } catch (RuntimeException e) {
      refused = e;
    }
    return refused.getMessage().length();
  }
}
