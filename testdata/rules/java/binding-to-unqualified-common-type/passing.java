import com.google.inject.AbstractModule;
import com.google.inject.name.Names;

class Wiring extends AbstractModule {
  @Override
  protected void configure() {
    bind(String.class).annotatedWith(Names.named("greeting")).toInstance("value");
    bind(Service.class).toInstance(new Service());
    bind(Runnable.class).to(Task.class);
  }
}

final class QuotedBinding {
  // bind(String.class).toInstance("value");
  private String quoted = "bind(String.class).toInstance(\"value\");";
}
