class Sample {
  boolean run(boolean a, boolean b, boolean c) {
    boolean first = a || (b && c);
    boolean second = (a || b) && c;
    boolean third = a || b || c;
    boolean fourth = a && b && c;
    // a || b && c
    String text = "a || b && c";
    return first && second && third && fourth;
  }
}
