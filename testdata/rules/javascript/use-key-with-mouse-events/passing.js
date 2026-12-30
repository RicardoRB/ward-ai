const d = <div onMouseOut={go} onBlur={b} />;
const e = <div onMouseOver={go} onFocus={f} />;
const f = <Foo onMouseOver={go} />;
export const spread = <div onMouseOver={show} {...props} />;
export const paired = <div onMouseOver={enter} {...{ onFocus: enter }} />;
export const later = <div onMouseOver={enter} onFocus={null} {...rest} />;
export const picked = <div onMouseOver={f} {...(on ? { onFocus: g } : {})} />;
