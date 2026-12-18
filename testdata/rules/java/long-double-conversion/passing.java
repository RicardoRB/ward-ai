final class Totals {
  static double scale(double factor) {
    return factor;
  }

  static double pick(double value) {
    return value;
  }

  static double pick(long value) {
    return value;
  }

  static long twice(long value) {
    return value * 2;
  }

  double run(long count, int small, double exact) {
    double cast = scale((double) count);
    double widened = scale(small);
    double constant = scale(3);
    double same = scale(exact);
    double overloaded = pick(count);
    return overloaded + cast + widened + constant + same + twice(count);
  }

  Gauge gauge(long count, double exact) {
    return new Gauge(count);
  }
}

final class Gauge {
  Gauge(double reading) {}
  Gauge(long reading) {}
}
