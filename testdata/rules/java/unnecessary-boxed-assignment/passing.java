class BoxingPassing {
  void box(int i, String s, Integer boxed) {
    Integer a = i;
    Integer b = Integer.valueOf(s);
    Object c = Integer.valueOf(i);
    Long d = Long.valueOf(i);
    Integer e = Integer.valueOf(boxed);
    Number f = Integer.valueOf(i);
  }
}
