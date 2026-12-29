import com.google.common.base.Optional;

class Names {
  private Optional<String> cached;

  Object nested(Optional<String> name) {
    return name.transform(value -> Optional.of(value));
  }

  Object stored() {
    return this.cached.transform(value -> Optional.fromNullable(value));
  }

  Object made(String value) {
    return Optional.fromNullable(value).transform(found -> Optional.absent());
  }
}
