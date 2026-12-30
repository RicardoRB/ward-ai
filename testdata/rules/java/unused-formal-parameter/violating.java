final class Helpers {
  private void show(String text, int count) {
    System.out.println(text);
  }
}

final class Lookalikes {
  private void readObject(String text) {
  }

  private void writeObject(ObjectOutputStream out, int extra) {
  }

  private void readThing(ObjectInputStream in) {
  }
}

final class OwnStream {
  private void readObject(ObjectInputStream in) {
  }
}

final class NotHooks implements java.io.Serializable {
  private static void readObject(java.io.ObjectInputStream in) {
  }

  private boolean writeObject(java.io.ObjectOutputStream out) {
    return true;
  }

  private void readObject(com.example.ObjectInputStream in) {
  }
}
