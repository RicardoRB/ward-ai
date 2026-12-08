import java.util.Locale; class Sample {
  String missing(int a) {
    return String.format("%s %s", a);
  }

  String wrongType(String s) {
    return String.format("%d", s);
  }

  String extra(int a) {
    return String.format("%d", a, a);
  }

  String unknown(int a) {
    return String.format("%q", a);
  }

  String locale(int a) {
    return String.format(Locale.ROOT, "%s %s", a);
  }
}




























class Constants {
  static final String TWO = "%s %s";
  static final String SPLIT = "%s" + " %s";

  String missing(int a) {
    return String.format(TWO, a);
  }

  String concatenated(int a) {
    return String.format(SPLIT, a);
  }

  String withLocale(int a) {
    return String.format(Locale.ROOT, TWO, a);
  }

  String otherClass(int a) {
    return String.format(Other.FMT, a);
  }
}

class Other {
  static final String FMT = "%s %s";
}

class FormattedWrong {
  String ask() {
    return "%s and %s".formatted("a");
  }
}
