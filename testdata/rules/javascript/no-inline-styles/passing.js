// <div style={{ color: "red" }} /> in a comment
const text = "style={{ color: 'red' }}";
const first = <div className="red" />;
const second = <div data-style="x" />;
const dynamic = <div style={{ height: size.h, top: 0 }} />;
const computed = <div style={{ transform: `translate(${x}px)` }} />;
const card = new ImageResponse(<div style={{ color: "red" }} />, { width: 10 });
