final class Sample implements Comparable<Sample> {
  public int compareTo(Sample other) {
    return Integer.MIN_VALUE;
  }
}

final class Order implements java.util.Comparator<String> {
  @Override
  public int compare(String left, String right) {
    return Integer.MIN_VALUE;
  }
}
