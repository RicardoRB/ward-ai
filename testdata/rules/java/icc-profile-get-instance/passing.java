
import java.awt.color.ICC_Profile;
import java.io.IOException;
import java.io.InputStream;

final class Profiles {
  // ICC_Profile.getInstance(name) is only a comment
  String text = "ICC_Profile.getInstance(name)";

  ICC_Profile load(InputStream input) throws IOException {
    return ICC_Profile.getInstance(input);
  }

  ICC_Profile of(byte[] bytes) {
    return ICC_Profile.getInstance(bytes);
  }
}
