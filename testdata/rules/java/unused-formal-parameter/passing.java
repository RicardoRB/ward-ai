import java.io.ObjectOutputStream;
final class Helpers {
  private void show(String text) {
    System.out.println(text);
  }
}

final class Proxied implements java.io.Serializable {
  private void readObject(java.io.ObjectInputStream in) throws java.io.IOException {
    throw new java.io.InvalidObjectException("use the proxy");
  }

  private void writeObject(ObjectOutputStream out) throws java.io.IOException {
    throw new java.io.NotSerializableException();
  }
}
