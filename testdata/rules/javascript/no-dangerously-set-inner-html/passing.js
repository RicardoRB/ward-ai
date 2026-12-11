const c = <div>x</div>;
const d = <div dangerouslySetInnerHtml={{ __html: "x" }} />;
// const a = <div dangerouslySetInnerHTML={{ __html: "x" }} />;
const quoted1032 = "const a = <div dangerouslySetInnerHTML={{ __html: \"x\" }} />;";
const templated1032 = `const a = <div dangerouslySetInnerHTML={{ __html: "x" }} />;`; // ward #1032
