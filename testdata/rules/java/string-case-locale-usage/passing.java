package demo;

import java.util.Locale;

final class Names {
  // name.toUpperCase() uses the default locale
  static final String TEXT = "name.toUpperCase()";

  String upper(String name) {
    return name.toUpperCase(Locale.ROOT);
  }

  String lower(String name) {
    return name.toLowerCase(Locale.ENGLISH);
  }

  String trimmed(String name) {
    return name.trim();
  }
}
