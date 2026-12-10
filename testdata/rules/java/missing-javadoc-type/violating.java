/** Documented. */
public class Documented {
  public enum Kind {
    A
  }

  public @interface Marker {
  }
}

public interface Events {
  record Created(String id) {}

  @interface Tag {
  }

  /** Documented. */
  record Deleted(String id) {}
}

/** Documented. */
public class Holder {
  private class Inner {
  }
}
