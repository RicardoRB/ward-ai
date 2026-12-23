class Sample {
  boolean check(String a, String b, Object o) {
    String local = b;
    String other = local;
    boolean x = local == other;
    return a == null || o == a;
  }
}

class Flags {
  boolean toggled(String text, String on) {
    if (text == on) return true;
    if (text == null) return false;
    return text.equals(on);
  }

  int order(String left, String right) {
    if (left == right) return 0;
    return left.compareTo(right);
  }

  boolean alike(String left, String right) {
    return left == right || left != null && left.equals(right);
  }

  boolean unlike(String left, String right) {
    return left != right && !left.equalsIgnoreCase(right);
  }

  boolean markedOff(String text) {
    if (text == OFF) return false;
    return text.length() > 0;
  }

  private static final String OFF = "off";

  boolean oneMissing(String left, String right) {
    if (left == null || right == null) return left == right;
    return left.equals(right);
  }

  boolean oneMissingChoice(String left, String right) {
    return left == null || right == null ? left == right : left.equals(right);
  }
}
