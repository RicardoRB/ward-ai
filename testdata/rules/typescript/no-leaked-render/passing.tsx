const view = <ul>{items.length > 0 && <li>first</li>}</ul>;
const flag = <ul>{ready && <li>first</li>}</ul>;
const text = "{items.length && <li />}";
const quoted = `{items.length && <li />}`;
// <ul>{items.length && <li />}</ul>
