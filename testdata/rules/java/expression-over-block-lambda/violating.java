class Violating {
  void run(java.util.List<String> names) {
    names.stream().map(name -> { return name.length(); });
    java.util.function.Supplier<String> supplier = () -> { return "x"; };
  }
}
