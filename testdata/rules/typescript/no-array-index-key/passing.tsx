const list = items.map((item) => <li key={item.id}>{item.name}</li>);
const second = items.map((item, index) => <li key={item.id}>{index}</li>);
const text = "items.map((item, index) => <li key={index} />)";
const quoted = `<li key={index} />`;
// items.map((item, index) => <li key={index} />);
