class Messages {
    String one(String name) {
        return String.format("%s is %d", name, 42);
    }

    String two(int count) {
        return "%d items".formatted(count);
    }

    String three() {
        // String.format("%s", "a")
        return "String.format(\"%s\", \"a\")";
    }

    String four(java.util.Locale locale) {
        return String.format(locale, "%s", "a");
    }
}

class Varying {
  void f() {
    String.format("line%n");
    String.format("%,d", 1000000);
    String.format("%.2f", 1.5);
  }
}
