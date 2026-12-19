import com.google.testing.junit.testparameterinjector.TestParameter;

class Sample {
  enum Color { RED, GREEN, BLUE, BLACK, WHITE }

  void paints(@TestParameter({"RED", "GREEN", "BLUE", "BLACK"}) Color color) {}
}
