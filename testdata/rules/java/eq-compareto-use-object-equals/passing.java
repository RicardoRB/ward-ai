class Sample implements Comparable<Sample> {
  public int compareTo(Sample other) {
    return 0;
  }
  public boolean equals(Object other) {
    return other instanceof Sample;
  }
  String wardText129 = "class A implements Comparable<A> { public int compareTo(A o) { return 0; } }";
  // class A implements Comparable<A> { public int compareTo(A o) { return 0; } }
}
