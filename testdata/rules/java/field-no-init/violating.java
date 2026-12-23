import org.jspecify.annotations.NullMarked;
import org.jspecify.annotations.Nullable;

@NullMarked
class Plain {
  private String name;
  private @Nullable String other;
  private String ready = "";
  private int count;
}

@NullMarked
class OnlyInTest {
  private String late;

  @Test
  void run() {
    late = "x";
  }
}

@NullMarked
class Around {
  private int count;

  enum Mode {
    ON;

    private String label;
  }
}

@NullMarked
class Elsewhere {
  private String name;

  {
    new Other().prepare();
  }

  static class Other {
    void prepare() {}
  }
}
