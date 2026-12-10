final class T {
  void run(java.util.List<String> a, java.util.Random r, int n) {
    Object x = Objects.requireNonNull(a);
  }

  void own() {
    Object y = Checks.requireNonNull("text");
  }

  void inherited() {
    Object z = requireNonNull("text");
  }

  void factories(Helper helper) {
    Object w = Objects.requireNonNull(newThing());
    Object v = Objects.requireNonNull(helper.newThing(1));
  }
}
