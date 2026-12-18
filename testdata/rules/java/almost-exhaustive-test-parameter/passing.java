import com.google.testing.junit.testparameterinjector.TestParameter;

class Sample {
  enum Color { RED, GREEN, BLUE, BLACK, WHITE }

  void paintsAll(@TestParameter Color color) {}

  void paintsFew(@TestParameter({"RED", "GREEN"}) Color color) {}
}
