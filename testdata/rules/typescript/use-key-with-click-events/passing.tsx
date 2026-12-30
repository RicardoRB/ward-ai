const f = <button onClick={go}>x</button>;
const g = <input onClick={go} />;
const h = <a href="x" onClick={go}>x</a>;
const i = <div onClick={go} onKeyDown={k} />;
const j = <Foo onClick={go} />;
const k = <select onClick={go} />;
const l = <div onClick={undefined} />;
const m = <div onClick={null} />;
export const veiled = <div aria-hidden="true" onClick={close} />;
