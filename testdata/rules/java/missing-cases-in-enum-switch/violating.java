enum Color {
  RED,
  GREEN,
  BLUE
}

final class Paint {
  int code(Color color) {
    switch (color) {
      case RED:
        return 1;
      case GREEN:
        return 2;
    }
    return 0;
  }
}
