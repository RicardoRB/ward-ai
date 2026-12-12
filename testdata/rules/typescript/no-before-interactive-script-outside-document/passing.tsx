import Script from 'next/script';

export default function Page() {
  return (
    <div>
      <Script src="/a.js" strategy="afterInteractive" />
      <Script src="/b.js" />
    </div>
  );
}

// <Script src="/a.js" strategy="beforeInteractive" />
const quoted1032 = '<Script src="/a.js" strategy="beforeInteractive" />';
const templated1032 = `<Script src="/a.js" strategy="beforeInteractive" />`; // ward #1032
