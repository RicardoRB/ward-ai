final class Shades {
  static float half(float value) {
    return value / 2;
  }

  float run(long level) {
    return half(level);
  }

  Dial dial(long level) {
    return new Dial(level);
  }
}

final class Dial {
  Dial(float value) {}
}
