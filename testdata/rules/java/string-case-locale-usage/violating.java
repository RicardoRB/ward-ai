package demo;

import java.util.Locale;

final class Names {
  String upper(String name) {
    return name.toUpperCase();
  }

  String lower(String name) {
    return name.toLowerCase();
  }
}

final class Cases {
  String upper(String name) {
    return name.toUpperCase().trim();
  }

  String upper(String name, java.util.Locale locale) {
    return name.toUpperCase(locale);
  }

  String lower(String name) {
    return name.toLowerCase();
  }

  String lower(String name, String locale) {
    return name + locale;
  }
}
