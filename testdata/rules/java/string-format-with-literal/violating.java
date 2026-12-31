class Messages {
    String one() {
        return String.format("%s is %d", "answer", 42);
    }

    String two() {
        return String.format("plain text");
    }

    String three() {
        return "%s-%s".formatted("a", 'b');
    }
}

class Fixed {
  void f() {
    String.format("%05d", 7);
  }
}
