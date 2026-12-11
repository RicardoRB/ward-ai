import javax.inject.Inject;

class Violating {
  @Inject private final Service service = null;
  @Inject final Repo repo;

  Violating(Repo repo) {
    this.repo = repo;
  }
}
