final class T implements Externalizable {
  private void readExternal(ObjectInput in) {}

  public void other() {}
}

final class QuotedJavaSePreventExtObjOverwrite {
  // public void readExternal(ObjectInput in) {}
  private String quoted = "public void readExternal(ObjectInput in) {}";
}

final class Once implements Externalizable {
  private boolean loaded;
  private int value;

  public synchronized void readExternal(ObjectInput in) throws IOException {
    if (!loaded) {
      value = in.readInt();
      loaded = true;
    }
  }
}

final class Locked implements Externalizable {
  private final Object lock = new Object();
  private boolean loaded;
  private int value;

  public void readExternal(ObjectInput in) throws IOException {
    synchronized (lock) {
      if (this.loaded) {
        throw new IllegalStateException();
      }
      value = in.readInt();
      this.loaded = true;
    }
  }
}

final class Delegating implements Externalizable {
  private boolean loaded;
  private int value;

  public void readExternal(ObjectInput in) throws IOException {
    load(in);
  }

  private synchronized void load(ObjectInput in) throws IOException {
    if (loaded) {
      return;
    }
    value = in.readInt();
    loaded = true;
  }
}
