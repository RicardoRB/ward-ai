import java.util.ArrayList;
import java.util.List;

class BadInstanceof {
  boolean string(String s) {
    return s instanceof String;
  }

  boolean self() {
    return this instanceof BadInstanceof;
  }

  boolean list(ArrayList<String> items) {
    return items instanceof List;
  }
}
