final class Sample {
  int reversed(Sample first, Sample second) {
    return second.compareTo(first);
  }
}

final class QuotedJavaRvNegatingResultOfCompareto {
  // return -first.compareTo(second);
  private String quoted = "return -first.compareTo(second);";
}
