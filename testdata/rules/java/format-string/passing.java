import java.util.Locale; 

















class Sample {
  String ok(int a, String s) {
    return String.format("%s %d %n%%", s, a);
  }

  String indexed(int a) {
    return String.format("%1$d %1$d", a);
  }

  String array(Object[] values) {
    return String.format("%s %s", values);
  }

  static final String FMT = "%-1s %s";

  String constant(String name) {
    return String.format(FMT, "name", name);
  }

  String twoVariables(int a, int b) {
    return String.format(FMT, a, b);
  }

  String locale(int a) {
    return String.format(Locale.ROOT, "%s %s", a, a);
  }
}


































class Constants {
  static final String TWO = "%s %s";
  static final String CALLED = prefix() + "%s";
  static String plain = "%s %s";

  String fits(int a) {
    return String.format(TWO, a, a);
  }

  String notConstant(int a) {
    return String.format(CALLED, a, a);
  }

  String notFinal(int a) {
    return String.format(plain, a);
  }

  String shadowed(String TWO, int a) {
    return String.format(TWO, a);
  }

  String otherClass(int a) {
    return String.format(Other.FMT, a, a);
  }
}

class Other {
  static final String FMT = "%s %s";
}

class Formatted {
  String ask() {
    return "What authors wrote the books %s and %s in the library?".formatted("The Hobbit",
        "The Lion, the Witch and the Wardrobe");
  }
}
