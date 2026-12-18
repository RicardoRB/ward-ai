import android.app.Fragment;
import android.app.DialogFragment;

class HiddenFragment extends Fragment {}

public class Outer {
  private static class Inner extends DialogFragment {}
}
