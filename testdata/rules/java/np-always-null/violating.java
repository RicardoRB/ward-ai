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
