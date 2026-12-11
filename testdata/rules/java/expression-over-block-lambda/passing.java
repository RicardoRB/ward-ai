class Passing {
  void run(java.util.List<String> names) {
    names.stream().map(name -> name.length());
    names.forEach(name -> { System.out.println(name); });
    names.stream().map(name -> { return; });
    names.stream().map(name -> {
      int size = name.length();
      return size;
    });
    names.forEach(returned -> { returned.trim(); });
  }
}
