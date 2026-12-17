import java.io.ObjectInputStream;
import javax.servlet.http.HttpServletRequest;
import org.yaml.snakeyaml.Yaml;
import org.yaml.snakeyaml.constructor.Constructor;
import org.yaml.snakeyaml.constructor.SafeConstructor;

class Import {
  Object direct(HttpServletRequest request) throws Exception {
    return new ObjectInputStream(request.getInputStream()).readObject();
  }

  Object propagated(HttpServletRequest request, Yaml yaml) throws Exception {
    String document = request.getParameter("config");
    return yaml.load(document);
  }

  // A value that another method of the file returns is followed.
  Object crossMethod(HttpServletRequest request, Yaml yaml) {
    String document = read(request);
    return yaml.load(document);
  }

  String read(HttpServletRequest request) {
    return request.getParameter("config");
  }

  Object plain(HttpServletRequest request) {
    Yaml yaml = new Yaml();
    return yaml.load(request.getParameter("config"));
  }

  // A Constructor of a class builds that class, so only SafeConstructor makes a Yaml safe.
  Object typed(HttpServletRequest request) {
    Yaml yaml = new Yaml(new Constructor(Object.class));
    return yaml.load(request.getParameter("config"));
  }

  // The Yaml is reassigned, so it is no longer known to be the safe one.
  Object reassigned(HttpServletRequest request, boolean strict) {
    Yaml yaml = new Yaml(new SafeConstructor());
    if (strict) {
      yaml = new Yaml();
    }
    return yaml.load(request.getParameter("config"));
  }
}
