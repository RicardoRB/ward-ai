import Script from "next/script";

const a = <Script id="init">{`window.dataLayer = [];`}</Script>;
const b = <Script id="init" dangerouslySetInnerHTML={{ __html: code }} />;
const c = <Script src="https://example.com/a.js" />;
const d = <Script {...props} />;
// const e = <Script>{`x`}</Script>;
const f = "<Script>x</Script>";
