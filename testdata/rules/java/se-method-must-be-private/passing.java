final class Data implements java.io.Serializable {
  private void readObject(ObjectInputStream in) {
  }
}

final class QuotedJavaSeMethodMustBePrivate {
  // public void readObject(ObjectInputStream in) {
  private String quoted = "public void readObject(ObjectInputStream in) {";
}
