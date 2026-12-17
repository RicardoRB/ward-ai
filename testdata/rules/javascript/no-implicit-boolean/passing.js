// <input disabled /> in a comment
const text = "<input disabled />";
const first = <input disabled={true} />;
const second = <input type="text" required={false} />;
const third = <input {...props} />;
