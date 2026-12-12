final class Version implements Comparable<Version> {
  long stamp;

  @Override
  public int compareTo(Version other) {
    return Long.compare(stamp, other.stamp);
  }

  int size() {
    return (int) (stamp - 1);
  }

  int compare(Long a, Long b) {
    return (int) a.longValue();
  }

  int compareText(String a) {
    // return (int) (a - b);
    String text = "return (int) (a - b);";
    return 0;
  }
}
