import com.google.inject.AbstractModule;

class Wiring extends AbstractModule {
  @Override
  protected void configure() {
    bind(String.class).toInstance("value");
    bind(Integer.class).toInstance(42);
    binder().bind(Long.class).toProvider(() -> 1L);
  }
}
