import com.google.inject.Inject;

class Passing {
  @Inject final Service guice = null;
  @Inject private Repo repo;
  private final Clock clock = null;

  // @Inject final Repo hidden;
  String note = "@Inject final Repo hidden;";
}
