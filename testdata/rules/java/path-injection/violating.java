import java.io.File;
import java.util.Set;
import java.sql.Connection;
import java.sql.Statement;
import javax.servlet.http.HttpServletRequest;
import org.springframework.web.bind.annotation.ModelAttribute;
import org.springframework.web.bind.annotation.RequestBody;

class Download {
  File find(HttpServletRequest request) {
    String name = request.getParameter("name");
    return new File("/data/" + name);
  }
}

class Report {
  Object write(HttpServletRequest request) throws Exception {
    String name = request.getParameter("name");
    return new java.io.PrintWriter("/data/" + name);
  }
}

class Properties {
  // A key that is not constant, or a property the deployment defines, is not trusted.
  File byName(String key) {
    return new File(System.getProperty(key));
  }

  File custom() {
    return new File(System.getProperty("app.upload.dir") + "/tmp");
  }

  File fromRequest(HttpServletRequest request) {
    return new File(System.getProperty("user.home"), request.getParameter("name"));
  }
}

// A request body or form entity is user input, and so are the values its getters return (#769).
class Generator {
  void body(@RequestBody Table table) {
    new File(table.getGenPath());
  }

  File form(@ModelAttribute Table table) {
    return new File(table.getGenPath() + File.separator + "out");
  }

  void throughHelper(@RequestBody Table table) {
    store(table);
  }

  // The call is the finding: the helper writes a file from its parameter.
  void store(Table table) {
    new File(table.getGenPath() + "/x");
  }

  void throughString(@RequestBody Table table) {
    writeAt(table.getGenPath());
  }

  void writeAt(String path) {
    new File(path);
  }

  void throughField(@RequestBody Table table) {
    String path = table.getGenPath();
    new File(path);
  }
}

// Near variants of the allow-list in passing.java that do not fix the value.
class NotAllowed {
  File afterTheBranch(HttpServletRequest request) {
    String biz = request.getParameter("biz");
    if ("bill".equals(biz)) {
      return new File("/data/upload/" + biz);
    }
    return new File("/data/other/" + biz);
  }

  File otherCondition(HttpServletRequest request) {
    String biz = request.getParameter("biz");
    if ("bill".equals(biz) || request.isSecure()) {
      return new File("/data/upload/" + biz);
    }
    return null;
  }

  File otherValue(HttpServletRequest request, String folder) {
    String biz = request.getParameter("biz");
    if ("bill".equals(folder)) {
      return new File("/data/upload/" + biz);
    }
    return null;
  }

  File checkWithoutExit(HttpServletRequest request) {
    String biz = request.getParameter("biz");
    if (!"bill".equals(biz) && !"invoice".equals(biz)) {
      System.out.println("unknown folder");
    }
    return new File("/data/upload/" + biz);
  }

  File exitOnlyWithAnotherCondition(HttpServletRequest request) {
    String biz = request.getParameter("biz");
    if (!"bill".equals(biz) && request.isSecure()) {
      return null;
    }
    return new File("/data/upload/" + biz);
  }

  File notEquals(HttpServletRequest request) {
    String biz = request.getParameter("biz");
    if (!"bill".equals(biz)) {
      return new File("/data/upload/" + biz);
    }
    return null;
  }

  File listOfAnotherValue(HttpServletRequest request, String folder) {
    String biz = request.getParameter("biz");
    if (Set.of("bill", "invoice").contains(folder)) {
      return new File("/data/upload/" + biz);
    }
    return null;
  }

  File switchWithDefault(HttpServletRequest request) {
    String biz = request.getParameter("biz");
    switch (biz) {
      default:
      case "bill":
        return new File("/data/upload/" + biz);
    }
  }

  File switchOnAnotherValue(HttpServletRequest request, String folder) {
    String biz = request.getParameter("biz");
    switch (folder) {
      case "bill":
        return new File("/data/upload/" + biz);
      default:
        return null;
    }
  }
}

// Near variants of the constants in passing.java.
class NotConstants {
  static String folder = "bill";
  static final String BILL = "bill";

  File nonFinalField(HttpServletRequest request) {
    String biz = request.getParameter("biz");
    if (folder.equals(biz)) {
      return new File("/data/upload/" + biz);
    }
    return null;
  }

  File listWithAVariable(HttpServletRequest request, String other) {
    String biz = request.getParameter("biz");
    if (Set.of(BILL, other).contains(biz)) {
      return new File("/data/upload/" + biz);
    }
    return null;
  }

  File switchValueWithDefault(HttpServletRequest request) {
    String biz = request.getParameter("biz");
    return switch (biz) {
      case "bill" -> new File("/data/upload");
      default -> new File("/data/other/" + biz);
    };
  }

  File ternaryElse(HttpServletRequest request) {
    String biz = request.getParameter("biz");
    return BILL.equals(biz) ? null : new File("/data/upload", biz);
  }

  File ternaryBothBranches(HttpServletRequest request) {
    String biz = request.getParameter("biz");
    return BILL.equals(biz) ? new File("/data/upload", biz) : new File("/data/other", biz);
  }
}
