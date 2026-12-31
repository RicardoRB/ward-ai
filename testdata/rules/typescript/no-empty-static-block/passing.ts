class C {
  static {
    init();
  }
}
function init() {}
// static {}
const quoted1032 = "static {}";
const templated1032 = `static {}`; // ward #1032
class Waiting {
  static {
    // filled by the build step
  }
}
