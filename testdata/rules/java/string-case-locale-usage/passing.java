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

final class Cases {
  String upper(String name) {
    return name.toUpperCase();
  }

  String upper(String name, java.util.Locale locale) {
    return name.toUpperCase(locale);
  }

  String lower(String name) {
    if (name == null) {
      return null;
    }
    return name.toLowerCase();
  }

  String lower(String name, java.util.Locale locale) {
    return name.toLowerCase(locale);
  }
}

final class Nullable {
  static String upper(String name) {
    return name == null ? null : name.toUpperCase();
  }

  static String upper(String name, java.util.Locale locale) {
    return name == null ? null : name.toUpperCase(locale);
  }
}
