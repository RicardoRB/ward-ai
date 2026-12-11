import java.io.ObjectInputStream;
import javax.servlet.http.HttpServletRequest;
import org.yaml.snakeyaml.LoaderOptions;
import org.yaml.snakeyaml.Yaml;
import org.yaml.snakeyaml.constructor.Constructor;
import org.yaml.snakeyaml.constructor.SafeConstructor;

class Import {
  Object constant(Yaml yaml) {
    return yaml.load("name: demo");
  }

  Object fromFile(java.io.InputStream stored) throws Exception {
    return new ObjectInputStream(stored).readObject();
  }

  private final Yaml fieldYaml = new Yaml(new SafeConstructor(new LoaderOptions()));

  // A Yaml made with a SafeConstructor builds only plain data, whatever the text it loads.
  Object safeLocal(HttpServletRequest request) {
    Yaml yaml = new Yaml(new SafeConstructor(new LoaderOptions()));
    return yaml.load(request.getParameter("config"));
  }

  Object safeChain(HttpServletRequest request) {
    return new Yaml(new SafeConstructor(new LoaderOptions())).load(request.getParameter("config"));
  }

  Object safeField(HttpServletRequest request) {
    return fieldYaml.load(request.getParameter("config"));
  }

  Object safeAll(HttpServletRequest request) {
    Yaml yaml = new Yaml(new SafeConstructor(new LoaderOptions()));
    return yaml.loadAll(request.getParameter("config"));
  }
}
