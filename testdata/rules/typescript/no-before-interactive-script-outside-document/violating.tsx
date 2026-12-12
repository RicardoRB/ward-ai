import Script from 'next/script';

export default function Page() {
  return (
    <div>
      <Script src="/a.js" strategy="beforeInteractive" />
    </div>
  );
}
