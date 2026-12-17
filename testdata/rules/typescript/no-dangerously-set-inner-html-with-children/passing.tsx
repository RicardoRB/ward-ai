const a = <div dangerouslySetInnerHTML={{ __html: html }} />;
const b = <div>child</div>;
const c = <p children={kid} />;
const text = '<div dangerouslySetInnerHTML={h}>x</div>';
// <div dangerouslySetInnerHTML={h}>x</div>
