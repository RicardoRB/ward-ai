package demo;

final class Sums {
  // total += extra
  static final String TEXT = "total += extra";

  long total(double extra, long wide, int small) {
    int count = 0;
    count += small;
    count += 1;
    long all = 0;
    all += wide;
    all += small;
    double real = 0;
    real += extra;
    byte b = 0;
    b += 1;
    return all + count;
  }
}
