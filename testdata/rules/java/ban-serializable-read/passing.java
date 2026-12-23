
final class Read {
  int load(java.io.Reader reader) throws Exception {
    return reader.read();
  }
}

final class Own implements java.io.Serializable {
  private void readObject(java.io.ObjectInputStream in) throws Exception {
    Object value = in.readObject();
  }

  Object roundTrip(Object value) throws Exception {
    java.io.ByteArrayOutputStream bytes = new java.io.ByteArrayOutputStream();
    try (java.io.ObjectOutputStream out = new java.io.ObjectOutputStream(bytes)) {
      out.writeObject(value);
    }
    try (java.io.ByteArrayInputStream in = new java.io.ByteArrayInputStream(bytes.toByteArray());
        java.io.ObjectInputStream objects = new java.io.ObjectInputStream(in)) {
      return objects.readObject();
    }
  }

  Object helped(Object value) throws Exception {
    byte[] data = serialize(value);
    return new java.io.ObjectInputStream(new java.io.ByteArrayInputStream(data)).readObject();
  }

  Object subclass(Object value) throws Exception {
    return new Loading(new java.io.ByteArrayInputStream(serialize(value))).readObject();
  }

  static byte[] serialize(Object value) throws Exception {
    java.io.ByteArrayOutputStream bytes = new java.io.ByteArrayOutputStream();
    write(value, bytes);
    return bytes.toByteArray();
  }

  static void write(Object value, java.io.OutputStream stream) throws Exception {
    java.util.Objects.requireNonNull(stream, "stream");
    try (java.io.ObjectOutputStream out = new java.io.ObjectOutputStream(stream)) {
      out.writeObject(value);
    }
  }

  static final class Loading extends java.io.ObjectInputStream {
    Loading(java.io.InputStream in) throws java.io.IOException {
      super(in);
    }
  }
}

final class Point implements java.io.Externalizable {
  private Object name;

  @Override
  public void writeExternal(java.io.ObjectOutput out) throws java.io.IOException {
    out.writeObject(name);
  }

  @Override
  public void readExternal(java.io.ObjectInput in)
      throws java.io.IOException, ClassNotFoundException {
    name = in.readObject();
  }
}
