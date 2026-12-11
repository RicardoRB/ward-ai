final class T implements Parcelable {
  public static final Creator<T> CREATOR = null;
}

abstract class A implements Parcelable {}

final class U implements ParcelableList {}

final class QuotedJavaParcelableCreator {
  // final class T implements Parcelable {
  private String quoted = "final class T implements Parcelable {";
}
