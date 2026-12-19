final class Shades {
  static float half(float value) {
    return value / 2;
  }

  float run(long level, int small, float exact, double wide) {
    float cast = half((float) level);
    float widened = half(small);
    float constant = half(8);
    float same = half(exact);
    return cast + widened + constant + same + (float) Math.sqrt(level) + (float) wide;
  }
}
