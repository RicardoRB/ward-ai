import org.jspecify.annotations.NullMarked;
import org.jspecify.annotations.Nullable;

@NullMarked
class Plain {
  private String name;
  private static String shared;
  private @Nullable String other;
  @Inject private String injected;

  {
    name = "x";
  }
}

@NullMarked
class WithConstructor {
  private String name;

  WithConstructor() {
    this.name = "";
  }
}

@NullMarked
@RequiredArgsConstructor
class Generated {
  private final @NonNull String name;
}

@NullMarked
class ClientTest {
  private String client;
  private String shared;
  private String legacy;
  @Autowired private String wired;
  @Mock private String mocked;
  @InjectMocks private String subject;

  @BeforeEach
  void setUp() {
    client = "c";
  }

  @BeforeAll
  void init() {
    shared = "s";
  }

  @Before
  void old() {
    this.legacy = "l";
  }
}

@NullMarked
class Holder {
  private int count;

  enum Mode {
    ON("on");

    private final String label;

    Mode(String label) {
      this.label = label;
    }
  }
}

@NullMarked
class Prepared {
  private String name;
  private String alias;

  {
    prepare();
  }

  private void prepare() {
    name = alias = "x";
  }
}

@NullMarked
class Session {
  private String user;
  private String host;
  private String path;
  private String first;
  private String second;
  private @Nullable String note;

  void initialiseSession(String user, @Nullable String given) {
    if (user.isEmpty()) {
      throw new IllegalArgumentException("initSession sets other = null");
    }
    this.user = user;
    host = (user.length() > 1) ? "a" : "b";
    first = second = "x";
    initPath();
    note = null;
  }

  private void initPath() {
    path = "/";
  }
}

@NullMarked
class Bean {
  private String label;
  private String loaded;

  @PostConstruct
  void ready() {
    label = "x";
    load();
  }

  private void load() {
    loaded = "y";
  }
}

@NullMarked
class Screen extends android.app.Activity {
  private String title;
  private String body;

  @Override
  protected void onCreate(android.os.Bundle state) {
    title = "";
    bind();
  }

  private void bind() {
    body = "";
  }
}

@NullMarked
class Generator extends javax.annotation.processing.AbstractProcessor {
  private String options;

  @Override
  public void init(javax.annotation.processing.ProcessingEnvironment environment) {
    options = "";
  }
}

@NullMarked
class Stage extends org.apache.flink.api.common.functions.AbstractRichFunction {
  private String state;

  @Override
  public void open(org.apache.flink.configuration.Configuration configuration) {
    state = "";
  }
}

@NullMarked
class Component {
  private String sink;
  private String source;

  @org.springframework.beans.factory.annotation.Autowired
  void setSink(String value) {
    sink = value;
  }

  @javax.inject.Inject
  void setSource(String value) {
    source = value;
  }
}
