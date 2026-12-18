final class Totals {
  static double scale(double factor) {
    return factor;
  }

  double run(long count) {
    return scale(count) + Math.sqrt(count);
  }

  Gauge gauge(long count) {
    return new Gauge(count);
  }
}

final class Gauge {
  Gauge(double reading) {}
}
