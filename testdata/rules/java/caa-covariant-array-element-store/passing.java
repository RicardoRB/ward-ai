class Passing {
  void m() {
    Object[] names = new String[2];
    names[0] = "ok";
    names[1] = null;
    Object[] any = new Object[2];
    any[0] = 5;
    Object[] later = new String[2];
    later = new Object[2];
    later[0] = 5;
    String[] typed = new String[2];
    typed[0] = "s";
    Object[] numbers = new Integer[1];
    numbers[0] = 7;
  }
}
