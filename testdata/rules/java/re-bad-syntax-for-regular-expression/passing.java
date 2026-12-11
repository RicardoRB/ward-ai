final class Check {
  static final String DOT = ".";

  Object test(String value, String other) {
    value.split("\\" + DOT);
    value.split("\\" + Other.SEPARATOR);
    value.split("\\" + other);
    value.replaceAll("[" + other, "x");
    value.split(DOT + "\\");
    return Pattern.compile("\\d+");
  }
}

interface Encoder {
  boolean matches(String raw, String encoded);
}

final class Passwords {
  boolean check(Encoder encoder) {
    return encoder.matches("?", "x");
  }
}

final class Literals {
  Object test() {
    Pattern.compile("${name}", Pattern.LITERAL);
    Pattern.compile("\\", Pattern.LITERAL | Pattern.CASE_INSENSITIVE);
    return Pattern.compile("a{1,2}b{3}c{4,}[{]\\{\\p{Alpha}\\Q{\\E");
  }
}
