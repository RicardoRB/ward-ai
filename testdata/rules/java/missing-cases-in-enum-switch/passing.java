enum Color {
  RED,
  GREEN,
  BLUE
}

final class Paint {
  int every(Color color) {
    switch (color) {
      case RED:
        return 1;
      case GREEN:
        return 2;
      case BLUE:
        return 3;
    }
    return 0;
  }

  int fallback(Color color) {
    switch (color) {
      case RED:
        return 1;
      default:
        return 0;
    }
  }

  int number(int value) {
    switch (value) {
      case 1:
        return 1;
    }
    return 0;
  }
}
