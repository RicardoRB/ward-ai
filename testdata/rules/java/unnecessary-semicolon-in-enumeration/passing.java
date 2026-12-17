class Passing {
  enum Mode { ON, OFF }

  enum Level {
    LOW, HIGH;

    int weight() {
      return 1;
    }
  }
}
