export const head = (
  <head>
    <link rel="preconnect" href="https://fonts.gstatic.com" crossOrigin="" />
    <link rel="stylesheet" href="https://example.org/a.css" />
    <link href="/local.css" />
  </head>
);

// <link href="https://fonts.gstatic.com" />
const quoted1032 = '<link href="https://fonts.gstatic.com" />';
const templated1032 = `<link href="https://fonts.gstatic.com" />`; // ward #1032
