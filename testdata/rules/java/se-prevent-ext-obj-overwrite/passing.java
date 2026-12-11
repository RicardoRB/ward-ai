final class T implements Externalizable {
  private void readExternal(ObjectInput in) {}

  public void other() {}
}

final class QuotedJavaSePreventExtObjOverwrite {
  // public void readExternal(ObjectInput in) {}
  private String quoted = "public void readExternal(ObjectInput in) {}";
}
