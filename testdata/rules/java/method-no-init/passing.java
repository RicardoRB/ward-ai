import org.jspecify.annotations.NullMarked;

@NullMarked
class Pair {
  private String left;
  private String right;

  Pair(String left, String right) {
    this.left = left;
    this.right = right;
  }

  Pair(String both) {
    this(both, both);
  }

  Pair() {
    init();
  }

  @Initializer
  void init() {
    left = "";
    right = "";
  }
}

@Entity
@NullMarked
class Item {
  @Id private String id;

  protected Item() {}
}

@Embeddable
@NullMarked
class Money {
  private String currency;

  public Money() {}
}

@MappedSuperclass
@NullMarked
class Base {
  private String id;

  protected Base() {}
}

@NullMarked
class Restarted {
  private String root;
  private String current;

  Restarted(String start) {
    restart(start);
  }

  private void restart(String start) {
    this.move(start);
  }

  private void move(String start) {
    root = current = start;
  }
}

@NullMarked
class Tables {
  private Tables() {}

  private static void load(Mode mode) {
    mode.keys = "k";
  }

  enum Mode {
    ON;

    private String keys;

    Mode() {
      load(this);
    }
  }
}

@NullMarked
class Bean {
  private String label;

  Bean() {}

  @PostConstruct
  void ready() {
    label = "x";
  }
}

@NullMarked
class Refused {
  private String name;

  Refused(boolean flag) {
    throw new UnsupportedOperationException();
  }

  Refused() {
    name = "";
  }
}

@NullMarked
class Injected {
  private String sink;

  Injected() {}

  @javax.inject.Inject
  void setSink(String value) {
    sink = value;
  }
}

@NullMarked
class Badge extends android.view.View {
  private String label;

  Badge() {
    super(null);
  }

  @Override
  protected void onFinishInflate() {
    label = "";
  }
}

@NullMarked
class SetOnEveryWay {
  private String name;

  SetOnEveryWay() {
  }

  @org.springframework.beans.factory.annotation.Autowired
  void wire(java.util.Map<String, String> values) {
    if (values.containsKey("name")) {
      name = values.get("name");
    } else {
      fill();
    }
  }

  private void fill() {
    try {
      name = "";
    } finally {
      log();
    }
  }

  private void log() {}
}
