const a = <a href="x" />;
const b = <a href="x"></a>;
const c = <a>   </a>;
const d = <a href="x" aria-label="x" />;
export const hollow = <a href="/a" title="next" />;
export const child = <Button><a href="/home" /></Button>;
export const nested = <Card footer={<div><a href="/x"></a></div>} />;
export const made = <Card render={() => <a href="/x"></a>} />;
export const listed = <Card items={[<a href="/x" />]} />;
