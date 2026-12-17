// <Card children={content} /> in a comment
const text = "<Card children={content} />";
const first = <Card>{content}</Card>;
const second = <Card title="a" />;
const third = <Card {...props} />;
