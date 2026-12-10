import java.io.File;
import org.springframework.web.bind.annotation.PathVariable;
import org.springframework.web.bind.annotation.RequestParam;

// The only sources of this file are annotated handler parameters, matched by their annotation and
// not by a name, so a rule must not be skipped for want of a named source.
class Files {
  File byName(@RequestParam String name) {
    return new File("/data/" + name);
  }

  File byPath(@PathVariable("dir") String dir) {
    return new File(dir, "index");
  }
}
