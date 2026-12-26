export function parse(text: string): number {
  try {
    return JSON.parse(text) as number;
  } catch (error) {
    return 0;
  }
}

export function load(text: string): string | null {
  try {
    return text.trim();
  } catch {
    return null;
  }
}

export function read(text: string): string {
  try {
    return decodeURIComponent(text);
  } catch (error) {
    console.warn('decoding failed');
    return text;
  }
}
