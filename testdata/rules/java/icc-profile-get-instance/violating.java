import java.awt.color.ICC_Profile;
import java.io.IOException;

final class Profiles {
  ICC_Profile load(String name) throws IOException {
    return ICC_Profile.getInstance(name);
  }
}
