class Passing {
  void run(java.util.List<String> names) {
    names.forEach(name -> System.out.println(name));
    names.forEach(_ -> System.out.println("x"));
    java.util.function.BiFunction<String, String, Integer> both = (left, right) -> left.length() + right.length();
    java.util.function.BiFunction<String, String, Integer> skip = (left, _) -> left.length();
    java.util.function.Supplier<String> none = () -> "x";
  }
}
