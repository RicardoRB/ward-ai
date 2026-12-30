enum Color {
  RED,
  BLUE
}

final class Pick {
  int code(Color color) {
    switch (color) {
      case RED:
        return 1;
      case BLUE:
        return 2;
      default:
        return 0;
    }
  }
}

final class Already {
  int code(Color color) {
    int x = 0;
    switch (color) {
      case RED:
        x = 1;
        break;
      case BLUE:
        x = 2;
        break;
      default:
        x = 3;
    }
    return x;
  }
}
