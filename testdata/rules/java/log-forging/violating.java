import java.net.URLDecoder;
import org.springframework.web.util.UriUtils;
import javax.servlet.http.HttpServletRequest;
import java.util.List;
import java.util.Map;
import java.util.Optional;
import javax.persistence.Entity;
import lombok.Data;
import org.slf4j.Logger;
import lombok.ToString;
import lombok.Value;
import org.springframework.web.bind.annotation.RequestBody;
class Audit {
  void direct(HttpServletRequest request, java.util.logging.Logger log) {
    log.info(request.getParameter("user"));
  }

  void propagated(HttpServletRequest request, org.slf4j.Logger log) {
    String user = request.getParameter("user");
    String line = "login by " + user;
    log.warn(line);
  }

  // A value that another method of the file returns is followed.
  void crossMethod(HttpServletRequest request, org.slf4j.Logger log) {
    String user = read(request);
    log.info(user);
  }

  String read(HttpServletRequest request) {
    return request.getParameter("user");
  }

  void onlyLineFeeds(HttpServletRequest request, org.slf4j.Logger log) {
    String user = request.getParameter("user");
    log.info(user.replace("\n", "_"));
  }

  void pairOnly(HttpServletRequest request, org.slf4j.Logger log) {
    String user = request.getParameter("user");
    log.info(user.replace("\r\n", "_"));
  }

  void groupBack(HttpServletRequest request, org.slf4j.Logger log) {
    String user = request.getParameter("user");
    log.info(user.replaceAll("([\\r\\n])", "$1"));
  }

  void callReceiverLineFeedsOnly(HttpServletRequest request, org.slf4j.Logger log) {
    String user = request.getParameter("user");
    log.info(String.valueOf(user).replace("\n", "_"));
  }

  // The helper does not remove the line breaks.
  void helperKeeps(HttpServletRequest request, org.slf4j.Logger log) {
    String user = request.getParameter("user");
    log.info(echo(user));
  }

  void helperLineFeedsOnly(HttpServletRequest request, org.slf4j.Logger log) {
    String user = request.getParameter("user");
    log.info(lineFeeds(user));
  }

  String echo(String value) {
    return value.trim();
  }

  String lineFeeds(String value) {
    return value.replace("\n", "_");
  }

  // These parts of the request can hold a line break.
  void queryString(HttpServletRequest request, org.slf4j.Logger log) {
    log.info(request.getQueryString());
  }

  void pathInfo(HttpServletRequest request, org.slf4j.Logger log) {
    log.info("path {}", request.getPathInfo());
  }

  // Decoding keeps the taint of the query string.
  void decodedQuery(HttpServletRequest request, org.slf4j.Logger log) throws Exception {
    String query = request.getQueryString();
    log.info(URLDecoder.decode(query, "UTF-8"));
  }

  void decodedQueryDirect(HttpServletRequest request, org.slf4j.Logger log) throws Exception {
    String path = URLDecoder.decode(request.getQueryString(), "UTF-8");
    log.warn("request " + path);
  }

  // Percent-decoding the request URI can produce a line break (%0A).
  void decodedUri(HttpServletRequest request, org.slf4j.Logger log) throws Exception {
    log.info(URLDecoder.decode(request.getRequestURI(), "UTF-8"));
  }

  void decodedUriSpring(HttpServletRequest request, org.slf4j.Logger log) {
    log.info("path {}", UriUtils.decode(request.getRequestURI(), "UTF-8"));
  }
}

// Each of these may write what the request holds, or Ward cannot prove that it does not.
class Named {
  String name;

  String getName() {
    return name;
  }
}

class OwnText {
  String name;

  public String toString() {
    return name;
  }
}

class InheritsText extends OwnText {}

class TextBelow {
  String name;
}

class Middle extends TextBelow {}

class Leaf extends Middle {
  public String toString() {
    return name;
  }
}

class TextAnonymous {
  String name;
}

class TextLocal {
  String name;
}

@Data
class WithData {
  String name;
}

@ToString
class WithToString {
  String name;
}

@Value
class WithValue {
  String name;
}

@lombok.Data
class DataBase {
  String name;
}

class BelowData extends DataBase {}

class DataAbove {
  String name;
}

@Data
class DataHeir extends DataAbove {}

@Audited
class Unlisted {
  String name;
}

class Listing extends java.util.ArrayList<String> {}

class Failure extends RuntimeException {}

abstract class Chars implements CharSequence {}

class Unresolved extends Elsewhere {}

record Pair(String name) {}

enum Choice { ONE }

interface Body {}

class Objects {
  void ownText(@RequestBody OwnText body, Logger log) {
    log.info("{}", body);
  }

  void inherited(@RequestBody InheritsText body, Logger log) {
    log.info("{}", body);
  }

  void subclass(@RequestBody TextBelow body, Logger log) {
    log.info("{}", body);
  }

  void anonymous(@RequestBody TextAnonymous body, Logger log) {
    new TextAnonymous() {
      public String toString() {
        return name;
      }
    };
    log.info("{}", body);
  }

  void local(@RequestBody TextLocal body, Logger log) {
    class Printed extends TextLocal {
      public String toString() {
        return name;
      }
    }
    log.info("{}", body);
  }

  void generated(@RequestBody WithData data, @RequestBody WithToString text, @RequestBody WithValue value, Logger log) {
    log.info("{}", data);
    log.info("{}", text);
    log.info("{}", value);
  }

  void generatedAround(@RequestBody BelowData below, @RequestBody DataAbove above, @RequestBody Unlisted other, Logger log) {
    log.info("{}", below);
    log.info("{}", above);
    log.info("{}", other);
  }

  void libraries(@RequestBody Listing list, @RequestBody Failure failure, @RequestBody Chars chars, @RequestBody Unresolved rest, Logger log) {
    log.info("{}", list);
    log.info("{}", failure);
    log.info("{}", chars);
    log.info("{}", rest);
  }

  void kinds(@RequestBody Pair pair, @RequestBody Choice choice, @RequestBody Body body, Logger log) {
    log.info("{}", pair);
    log.info("{}", choice);
    log.info("{}", body);
  }

  <T extends Named> void variable(@RequestBody T body, Logger log) {
    log.info("{}", body);
  }

  void content(@RequestBody String text, @RequestBody Integer number, @RequestBody Object any, Logger log) {
    log.info("{}", text);
    log.info("{}", number);
    log.info("{}", any);
  }

  void holders(@RequestBody List<Named> list, @RequestBody Named[] array, @RequestBody Optional<Named> optional, @RequestBody Map<String, Named> map, Logger log) {
    log.info("{}", list);
    log.info("{}", array);
    log.info("{}", optional);
    log.info("{}", map);
  }

  // The type is not known.
  void unknown(@RequestBody Missing body, Logger log) {
    log.info("{}", body);
  }

  // What the object holds is written, not the object.
  void parts(@RequestBody Named body, Logger log) {
    log.info(body.getName());
    log.info("{}", body.name);
    log.info("name " + body.name);
    log.info(String.valueOf(body.getName()));
    log.info("{} {}", body, body.getName());
    log.info("{}", body.getName().trim());
    log.info("saving " + body);
    log.info("{}", String.valueOf(body));
  }
}

// Annotations of a member class, in each kind of holder.
class Holder {
  @Data
  public static class Generated {
    String name;
  }

  public static class Parent {
    String name;
  }

  @Data
  static class Child extends Parent {}
}

record Carrier(String id) {
  @ToString
  static class Generated {
    String name;
  }

  static class Parent {}

  @Value
  static class Child extends Parent {}
}

enum Shelf {
  ONE;

  @Value
  static class Generated {
    String name;
  }

  static class Parent {}

  @Data
  static class Child extends Parent {}
}

interface Contract {
  @Printed
  class Generated {
    String name;
  }

  class Parent {}

  @ToString
  class Child extends Parent {}
}

class Nested {
  void members(@RequestBody Holder.Generated a, @RequestBody Carrier.Generated b, @RequestBody Shelf.Generated c, @RequestBody Contract.Generated d, Logger log) {
    log.info("{}", a);
    log.info("{}", b);
    log.info("{}", c);
    log.info("{}", d);
  }

  void heirs(@RequestBody Holder.Parent a, @RequestBody Carrier.Parent b, @RequestBody Shelf.Parent c, @RequestBody Contract.Parent d, Logger log) {
    log.info("{}", a);
    log.info("{}", b);
    log.info("{}", c);
    log.info("{}", d);
  }
}

// The reader may build another class than the declared one, and that one may write its content.
@com.fasterxml.jackson.annotation.JsonTypeInfo(use = com.fasterxml.jackson.annotation.JsonTypeInfo.Id.CLASS)
class Chosen {
  String name;
}

@com.fasterxml.jackson.annotation.JsonSubTypes({})
class Listed {
  String name;
}

@com.fasterxml.jackson.databind.annotation.JsonDeserialize(as = Object.class)
class Replaced {
  String name;
}

class Polymorphic {
  void read(@RequestBody Chosen a, @RequestBody Listed b, @RequestBody Replaced c, Logger log) {
    log.info("{}", a);
    log.info("{}", b);
    log.info("{}", c);
  }
}

class Visitor {
  String nick;

  String getName() {
    return nick;
  }
}

// The object writes only its identity, but each helper writes something it holds.
class Helped {
  private final Logger log = null;
  private final AppLog appLog = new AppLog();

  void read(@RequestBody Visitor a, @RequestBody Visitor b, @RequestBody Visitor c, @RequestBody Visitor d) {
    say(a);
    new Teller().tell(b);
    Teller.shout(c);
    appLog.info(d);
  }

  private void say(Visitor visitor) {
    log.info("{}", visitor.getName());
  }
}

class Teller {
  private static final Logger LOG = null;

  void tell(Visitor visitor) {
    String name = visitor.getName();
    LOG.info("{}", name);
  }

  static void shout(Object given) {
    LOG.info("{}", ((Visitor) given).nick);
  }
}

class AppLog {
  private static final Logger LOG = null;

  void info(Visitor visitor) {
    LOG.info("{}", visitor.getName());
  }
}
