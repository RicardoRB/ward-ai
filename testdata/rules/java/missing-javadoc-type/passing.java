/** Documented. */
public class Documented {
  /** Documented too. */
  public enum Kind {
    A
  }

  class Hidden {
  }

  @Generated
  public class Skipped {
  }
}

/** Documented. */
public interface Events {
  /** Documented. */
  record Created(String id) {}
}

interface Hidden {
  record Quiet(String id) {}
}

@javax.annotation.processing.Generated("tool")
public class Written {}
