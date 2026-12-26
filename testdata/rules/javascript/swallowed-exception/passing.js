export function parse(text) {
  try {
    return JSON.parse(text);
  } catch (error) {
    console.error(error);
    return 0;
  }
}

export function load(text) {
  try {
    return text.trim();
  } catch (error) {
    throw new Error('load failed', { cause: error });
  }
}

export function quiet(text) {
  try {
    text.trim();
  } catch (error) {
    return;
  }
}
