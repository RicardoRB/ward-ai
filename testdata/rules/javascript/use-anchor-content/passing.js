const e = <a href="x">text</a>;
const f = <a href="x">{children}</a>;
const g = <a href="x"><span /></a>;
export const filled = <a href="/a" dangerouslySetInnerHTML={markup} />;
export const rendered = <Button render={<a href="/home" />}>Home</Button>;
export const keyed = <Trans components={{ link: <a href="/x" /> }} render={(<a href="/y" />)} />;
