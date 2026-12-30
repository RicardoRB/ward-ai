const k1 = <ul><li>a</li></ul>;
const k2 = <ol><li>a</li></ol>;
const k3 = <ul><><li /></></ul>;
const k4 = <menu><li /></menu>;
const k5 = <li />;
const k6 = <ul>{x ? <li /> : null}</ul>;
export const wrapped = <List><li>one</li></List>;
export const member = <Menu.Items><li>two</li></Menu.Items>;
