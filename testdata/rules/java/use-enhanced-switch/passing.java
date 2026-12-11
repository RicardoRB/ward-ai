class Sample {
  void run(int code, java.util.List<String> log) {
    switch (code) {
      case 1:
        log.add("one");
      case 2:
        log.add("two");
        break;
      default:
        break;
    }
    switch (code) {
      case 3:
        if (log.isEmpty()) {
          break;
        }
        log.add("three");
        break;
      default:
        break;
    }
    String text = switch (code) {
      case 1 -> "a";
      default -> "b";
    };
    // switch (code) { case 1: break; }
    String quoted = "switch (code) { case 1: break; }";
  }
}
