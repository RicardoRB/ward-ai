const w = globalThis;
const width = window.innerWidth;
self.postMessage("ready");
window.addEventListener("resize", layout);
