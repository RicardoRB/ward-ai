class ServiceTest {
  void setUp() {}

  @BeforeEach
  void setup() {}

  @AfterEach
  public void teardown() {}

  static final class LabSetup {
    private LabSetup() {}

    LabSetup setup() {
      return this;
    }
  }
  String wardText205 = "public void setup() {}";
  // public void setup() {}
}

class Server {
  public void setup() {}

  void teardown() {}
}
