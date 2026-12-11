import com.google.inject.AbstractModule;

class Passing extends AbstractModule {
  private final String host;

  Passing(String host) {
    this.host = host;
  }

  @Override
  protected void configure() {}
}

class NotAModule {
  private String host;

  // private String hidden;
  String note = "private String hidden;";
}
