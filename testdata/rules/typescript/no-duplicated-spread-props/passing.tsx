const a = <X {...props} {...other} />;
const b = <div {...props.a} {...props.b}>text</div>;
const c = <X {...props} id="x" />;
const text = '<X {...props} {...props} />';
// <X {...props} {...props} />
