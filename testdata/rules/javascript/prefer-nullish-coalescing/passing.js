const a = value ?? fallback;
const b = value != null ? other : fallback;
const c = value !== null ? value : fallback;
const text = "value != null ? value : fallback";
const quoted = `value != null ? value : fallback`;
// value != null ? value : fallback
