const a = <div onMouseOver={go} />;
const b = <button onMouseOver={go}>x</button>;
const c = <div onMouseOut={go} />;
export const bare = <div onMouseOut={hide} />;
export const known = <div onMouseOver={enter} {...{ id: "x" }} />;
export const removed = <div onMouseOver={enter} {...rest} onFocus={null} />;
export const either = <div onMouseOver={f} {...(on ? { id: "a" } : {})} />;
export const both = <div onMouseOver={f} {...(on && { id: "a" })} />;
