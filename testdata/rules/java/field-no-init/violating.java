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

@NullMarked
class Reset {
  private String cleared;
  private String sometimes;
  private String late;
  private String fromNullable;
  private String fromLocal;
  private String either;
  private String other;
  private String unused;
  private String word;

  void init(@Nullable String given) {
    String none = null;
    cleared = "x";
    cleared = null;
    if (word.isEmpty()) {
      sometimes = "x";
    }
    fromNullable = given;
    fromLocal = none;
    either = word.isEmpty() ? "x" : null;
    if (word.isEmpty()) {
      return;
    }
    late = "x";
  }

  private void initUnused() {
    unused = "x";
  }

  void initial() {
    other = "x";
  }

  void setWord() {
    word = "x";
  }
}

@NullMarked
class Screen extends android.app.Activity {
  private String late;

  protected void onResume() {
    late = "";
  }
}

@NullMarked
class NotAScreen {
  private String title;

  void onCreate() {
    title = "";
  }
}

@NullMarked
class Component {
  private String sink;

  @org.springframework.beans.factory.annotation.Autowired(required = false)
  void setSink(String value) {
    sink = value;
  }
}

@interface Autowired {}

@interface Inject {}

@NullMarked
class OwnMarkers {
  private String sink; // hit

  @Autowired
  void setSink(String value) {
    sink = value;
  }

  @Inject
  void other(String value) {
    sink = value;
  }
}

class View {}

@NullMarked
class OwnScreen extends View {
  private String title; // hit

  void onFinishInflate() {
    title = "";
  }
}
