export function parse(text) {
  try {
    return JSON.parse(text);
  } catch (error) {
    return 0;
  }
}

export function load(text) {
  try {
    return text.trim();
  } catch {
    return null;
  }
}
