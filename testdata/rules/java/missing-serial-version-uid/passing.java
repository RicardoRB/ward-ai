class Session implements java.io.Serializable {
  private static final long serialVersionUID = 1L;
  private String id;
}

class SerializableFieldCheck implements Runnable {
  public void run() {}
}

final class QuotedJavaMissingSerialVersionUid {
  // class Session implements java.io.Serializable {
  private String quoted = "class Session implements java.io.Serializable {";
}
