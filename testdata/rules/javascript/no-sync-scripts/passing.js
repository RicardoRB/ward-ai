// <script src="/a.js" /> in a comment
const text = "<script src='/a.js'>";
const first = <script src="/a.js" async />;
const second = <script src="/b.js" defer></script>;
const third = <script>run();</script>;
const fourth = <img src="/c.png" />;
export const module = <script src="/a.js" type="module" />;
