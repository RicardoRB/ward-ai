final class Read {
  Object load(java.io.ObjectInputStream input) throws Exception {
    return input.readObject();
  }
}

final class Foreign implements java.io.Serializable {
  public void readObject(java.io.ObjectInputStream in) throws Exception {
    Object value = in.readObject();
  }

  private void readObject(java.io.ObjectInputStream in, java.io.ObjectInputStream other)
      throws Exception {
    other.readObject();
  }

  Object helper(byte[] data) throws Exception {
    return new java.io.ObjectInputStream(new java.io.ByteArrayInputStream(data)).readObject();
  }

  Object session(javax.net.ssl.SSLSession session) throws Exception {
    return new java.io.ObjectInputStream(
            new java.io.ByteArrayInputStream((byte[]) session.getValue("data")))
        .readObject();
  }

  Object raw(byte[] input) throws Exception {
    java.io.ByteArrayOutputStream bytes = new java.io.ByteArrayOutputStream();
    bytes.write(input);
    return new java.io.ObjectInputStream(new java.io.ByteArrayInputStream(bytes.toByteArray()))
        .readObject();
  }

  Object mixed(Object value, byte[] input) throws Exception {
    java.io.ByteArrayOutputStream bytes = new java.io.ByteArrayOutputStream();
    new java.io.ObjectOutputStream(bytes).writeObject(value);
    bytes.write(input);
    return new java.io.ObjectInputStream(new java.io.ByteArrayInputStream(bytes.toByteArray()))
        .readObject();
  }

  Object fromHelper(byte[] input) throws Exception {
    return new java.io.ObjectInputStream(new java.io.ByteArrayInputStream(copy(input))).readObject();
  }

  static byte[] copy(byte[] input) throws Exception {
    java.io.ByteArrayOutputStream bytes = new java.io.ByteArrayOutputStream();
    bytes.write(input);
    return bytes.toByteArray();
  }

  static final class Hook implements java.io.Serializable {
    private void readObject(java.io.ObjectInputStream in) throws Exception {
      new java.io.ObjectInputStream(System.in).readObject();
    }
  }
}

final class NotExternal {
  Object name;

  public void readExternal(java.io.ObjectInput in) throws Exception {
    name = in.readObject();
  }
}

final class Other implements java.io.Externalizable {
  Object name;

  public void writeExternal(java.io.ObjectOutput out) {}

  public void readExternal(java.io.ObjectInput in) throws java.io.IOException, ClassNotFoundException {
    name = new java.io.ObjectInputStream(System.in).readObject();
  }

  public void readExternal(java.io.ObjectInput in, int count) throws Exception {
    name = in.readObject();
  }
}
