const a = <div dangerouslySetInnerHTML={{ __html: html }}>child</div>;
const b = <div dangerouslySetInnerHTML={{ __html: html }} children={kid} />;
