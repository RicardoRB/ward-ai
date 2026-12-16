import { StrictMode } from "react";
import { createRoot } from "react-dom/client";

const TITLE = "Vite React fixture";
const root = document.querySelector("#root");
if (root === null) {
  throw new Error("the page has no #root element");
}

createRoot(root).render(<StrictMode>
    <h1>{TITLE}</h1>
  </StrictMode>);
