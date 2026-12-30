class Names {
  String lower(String name) {
    return name.toLowerCase();
  }
}

class Label {
  String toUpperCase() {
    return "A";
  }

  static String other(String label) {
    return label.toUpperCase();
  }
}

class Token {
  String toLowerCase() {
    return "";
  }
}

class Reader2 {
  private Token word;

  void each(java.util.List<String> words) {
    for (String word : words) {
      word.toLowerCase(); // BAD
    }
  }

  void pattern(Object o) {
    if (o instanceof String word) {
      word.toLowerCase(); // BAD
    }
  }

  void lambda(java.util.List<String> words) {
    words.forEach(word -> word.toLowerCase()); // BAD
  }
}
