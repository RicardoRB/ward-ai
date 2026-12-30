class Names {
  String lower(String name) {
    return name.toLowerCase(java.util.Locale.ROOT);
  }
}

final class QuotedJavaUseLocaleWithCaseConversions {
  // return name.toLowerCase();
  private String quoted = "return name.toLowerCase();";
}

class Code {
  String toLowerCase() {
    return "a";
  }

  static String own(Code code) {
    return code.toLowerCase();
  }
}
