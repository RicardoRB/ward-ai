const a = <div onClick={go} />;
const b = <span onClick={go} />;
const c = <a onClick={go} />;
const d = <li onClick={go} />;
const e = <div onClick={go} {...p} />;
export const shown = <div aria-hidden="false" onClick={close} />;
export const maybe = <div aria-hidden={closed} onClick={close} />;
