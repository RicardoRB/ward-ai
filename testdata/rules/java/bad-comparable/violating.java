final class Version implements Comparable<Version> {
  long stamp;

  @Override
  public int compareTo(Version other) {
    return (int) (stamp - other.stamp);
  }

  int compare(Long a, Long b) {
    return (int) (a - b);
  }
}
