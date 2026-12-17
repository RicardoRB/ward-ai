import Script from "next/script";

const a = <Script>{`window.dataLayer = [];`}</Script>;
const b = <Script dangerouslySetInnerHTML={{ __html: code }} />;
