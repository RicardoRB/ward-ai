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
