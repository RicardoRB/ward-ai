import com.google.inject.AbstractModule;

class Violating extends AbstractModule {
  private String host;
  private int port = 80;
  private final String name = "x";
  private static int count;

  @Override
  protected void configure() {}
}
