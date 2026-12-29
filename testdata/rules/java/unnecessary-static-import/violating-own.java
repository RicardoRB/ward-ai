package app.shapes;

import static app.shapes.Shapes.Circle;
import static app.shapes.Shapes.Grid.Cell;

class Shapes {
  static final int SIDES = 4;

  static class Circle {}

  interface Grid {
    final class Cell {}
  }
}
