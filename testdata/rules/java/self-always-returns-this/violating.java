abstract class Builder {
  private final Builder fallback = null;

  Builder self() {
    if (fallback != null) {
      return fallback;
    }
    return this;
  }

  Builder getThis() {
    return new Builder() {};
  }
}
