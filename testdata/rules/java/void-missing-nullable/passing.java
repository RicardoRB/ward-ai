import org.jspecify.annotations.NullMarked;
import org.jspecify.annotations.Nullable;

@NullMarked
final class Tasks {
  @Nullable Void run() {
    return null;
  }

  void other() {}

  // Void run() is only a comment
  String text = "Void run()";
}
