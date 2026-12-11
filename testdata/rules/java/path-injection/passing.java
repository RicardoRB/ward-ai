import java.io.File;
import java.util.Set;
import org.apache.commons.io.FilenameUtils;
import java.sql.Connection;
import java.sql.Statement;
import javax.servlet.http.HttpServletRequest;
import org.springframework.web.bind.annotation.RequestBody;

class Download {
  File find(HttpServletRequest request) {
    String name = request.getParameter("name");
    return new File("/data/report.txt");
  }
}

class Report {
  Object write(HttpServletRequest request) throws Exception {
    String name = request.getParameter("name");
    return new java.io.PrintWriter("/data/report.txt");
  }
}

class Temp {
  // The JVM sets these properties from the operating system, not from a request.
  File home() {
    return new File(System.getProperty("user.home") + "/.app/tmp");
  }

  File local() {
    String location = System.getProperty("java.io.tmpdir") + "/app";
    return new File(location);
  }

  File withDefault() {
    return new File(System.getProperty("user.dir", "."), "data");
  }

  File runtimeLibrary() {
    return new File(System.getProperty("java.home"), "lib");
  }

  File helper() {
    return new File(base(), "cache");
  }

  String base() {
    return System.getProperty("user.home");
  }
}

// The getters of a value that is not bound from the request are not input, and neither is a
// getter of a bound entity that is only compared (#769).
class GeneratorNear {
  private final Settings settings = new Settings();

  File fixedDirectory() {
    return new File(settings.getGenPath());
  }

  void nameOnly(@RequestBody Table table) {
    new File("/data/" + FilenameUtils.getName(table.getGenPath()));
  }

  void allowListed(@RequestBody Table table) {
    if (!"a".equals(table.getGenPath())) {
      throw new IllegalArgumentException();
    }
    new File("/data/fixed");
  }
}

// An entity that is loaded again after a handler bound its type is only possibly user-edited, so
// it is not reported unless min-confidence is "possible" (see violating-entity.java).
class StoredController {
  void save(@RequestBody Stored stored) {}
}

class StoredService {
  private final StoredMapper mapper = new StoredMapper();

  File target(String name) {
    Stored stored = mapper.selectByName(name);
    return new File(stored.getGenPath());
  }
}

// A request value that is compared for equality with constants only reaches the path on a branch
// where it is one of them.
class Allowed {
  private static final Set<String> FOLDERS = Set.of("bill", "invoice");

  File orEquals(HttpServletRequest request) {
    String biz = request.getParameter("biz");
    if ("bill".equals(biz) || "invoice".equals(biz)) {
      return new File("/data/upload/" + biz);
    }
    return null;
  }

  File reversed(HttpServletRequest request) {
    String biz = request.getParameter("biz");
    if (biz.equals("bill") || biz.equalsIgnoreCase("invoice")) {
      return new File("/data/upload/" + biz);
    }
    return null;
  }

  File exitUnlessListed(HttpServletRequest request) {
    String biz = request.getParameter("biz");
    if (!"bill".equals(biz) && !"invoice".equals(biz)) {
      throw new IllegalArgumentException("folder");
    }
    return new File("/data/upload/" + biz);
  }

  File withElse(HttpServletRequest request) {
    String biz = request.getParameter("biz");
    if (!"bill".equals(biz) && !"invoice".equals(biz)) {
      return null;
    } else {
      return new File("/data/upload/" + biz);
    }
  }

  File listedInline(HttpServletRequest request) {
    String biz = request.getParameter("biz");
    if (Set.of("bill", "invoice").contains(biz)) {
      return new File("/data/upload/" + biz);
    }
    return null;
  }

  File listedField(HttpServletRequest request) {
    String biz = request.getParameter("biz");
    if (FOLDERS.contains(biz)) {
      return new File("/data/upload/" + biz);
    }
    return null;
  }

  File withAnotherCondition(HttpServletRequest request) {
    String biz = request.getParameter("biz");
    if ("bill".equals(biz) && request.isSecure()) {
      return new File("/data/upload/" + biz);
    }
    return null;
  }

  File switchStatement(HttpServletRequest request) {
    String biz = request.getParameter("biz");
    switch (biz) {
      case "bill":
      case "invoice":
        return new File("/data/upload/" + biz);
      default:
        return null;
    }
  }

  File switchRule(HttpServletRequest request) {
    String biz = request.getParameter("biz");
    switch (biz) {
      case "bill", "invoice" -> {
        return new File("/data/upload/" + biz);
      }
      default -> {
        return null;
      }
    }
  }
}

class Names {
  static final String BILL = "bill";
}

// Named constants, enum labels, a switch expression and a ternary also fix the value.
class Constants {
  static final String BILL = "bill";
  static final String INVOICE = "invoice";

  enum Kind { FIRST, SECOND }

  File named(HttpServletRequest request) {
    String biz = request.getParameter("biz");
    if (BILL.equals(biz) || biz.equals(INVOICE)) {
      return new File("/data/upload/" + biz);
    }
    return null;
  }

  File qualified(HttpServletRequest request) {
    String biz = request.getParameter("biz");
    if (Names.BILL.equals(biz)) {
      return new File("/data/upload/" + biz);
    }
    return null;
  }

  File listed(HttpServletRequest request) {
    String biz = request.getParameter("biz");
    if (Set.of(BILL, INVOICE, "other").contains(biz)) {
      return new File("/data/upload/" + biz);
    }
    return null;
  }

  File switchOnNames(HttpServletRequest request) {
    String biz = request.getParameter("biz");
    switch (biz) {
      case BILL:
      case INVOICE:
        return new File("/data/upload/" + biz);
      default:
        return null;
    }
  }

  File switchOnEnum(HttpServletRequest request) {
    Kind kind = Kind.valueOf(request.getParameter("kind"));
    switch (kind) {
      case FIRST:
        return new File("/data/upload/" + kind);
      default:
        return null;
    }
  }

  File switchValue(HttpServletRequest request) {
    String biz = request.getParameter("biz");
    return switch (biz) {
      case "bill", "invoice" -> new File("/data/upload/" + biz);
      default -> null;
    };
  }

  File ternary(HttpServletRequest request) {
    String biz = request.getParameter("biz");
    return "bill".equals(biz) ? new File("/data/upload", biz) : null;
  }

  File assignedTernary(HttpServletRequest request) {
    String biz = request.getParameter("biz");
    File found = null;
    found = BILL.equals(biz) ? new File("/data/upload", biz) : null;
    return found;
  }
}
