final class T implements Externalizable {
  public void readExternal(ObjectInput in) {}
}

final class NeverSet implements Externalizable {
  private boolean loaded;
  private int value;

  public void readExternal(ObjectInput in) throws IOException {
    if (!loaded) {
      value = in.readInt();
    }
  }
}

final class Reset implements Externalizable {
  private boolean loaded;
  private int value;

  public void readExternal(ObjectInput in) throws IOException {
    if (loaded) {
      return;
    }
    value = in.readInt();
    loaded = true;
  }

  public void clear() {
    loaded = false;
  }
}

final class Late implements Externalizable {
  private boolean loaded;
  private int value;

  public void readExternal(ObjectInput in) throws IOException {
    value = in.readInt();
    if (loaded) {
      return;
    }
    loaded = true;
  }
}

final class Constructed implements Externalizable {
  private boolean loaded;
  private int value;

  public Constructed() {}

  Constructed(int value) {
    this.value = value;
  }

  public void readExternal(ObjectInput in) throws IOException {
    if (!loaded) {
      value = in.readInt();
      loaded = true;
    }
  }
}

final class Overloaded implements Externalizable {
  private boolean loaded;
  private int value;

  public void readExternal(ObjectInput in) throws IOException {
    fill(in);
  }

  private void fill(ObjectInput in) throws IOException {
    value = in.readInt();
  }

  private void fill() {
    if (loaded) {
      return;
    }
    loaded = true;
  }
}

final class LeavesEarly implements Externalizable {
  private boolean loaded;
  private int value;

  public void readExternal(ObjectInput in) throws IOException {
    if (loaded) {
      return;
    }
    value = in.readInt();
    if (value < 0) {
      return;
    }
    loaded = true;
  }
}

final class LeavesTheBlock implements Externalizable {
  private boolean loaded;
  private int value;

  public void readExternal(ObjectInput in) throws IOException {
    if (!loaded) {
      value = in.readInt();
      if (value < 0) {
        return;
      }
      loaded = true;
    }
  }
}
