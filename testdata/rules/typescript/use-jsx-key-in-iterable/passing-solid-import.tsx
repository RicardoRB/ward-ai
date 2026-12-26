import { render } from "solid-js/web";

export const list = () => <ul>{items.map((item) => <li>{item}</li>)}</ul>;
export const other = items.map((item) => (<li class="row">{item}</li>));
