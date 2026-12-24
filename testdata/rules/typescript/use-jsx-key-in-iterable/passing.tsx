import { createElement } from "react";
const keyed = items.map((item) => <li key={item.id}>{item.name}</li>);
const plain = items.map((item) => item.name);
const text = "items.map((item) => <li>{item}</li>)";
const quoted = `<li>{item}</li>`;
// items.map((item) => <li>{item}</li>);
