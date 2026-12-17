class Violating {
  void run(java.util.List<String> names) {
    names.forEach(name -> System.out.println("x"));
    java.util.function.BiFunction<String, String, Integer> pick = (left, right) -> left.length();
  }
}
