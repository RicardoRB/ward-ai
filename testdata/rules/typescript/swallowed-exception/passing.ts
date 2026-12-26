export function parse(text: string): number {
  try {
    return JSON.parse(text) as number;
  } catch (error) {
    console.error(error);
    return 0;
  }
}

export function load(text: string): string {
  try {
    return text.trim();
  } catch (error) {
    throw new Error('load failed', { cause: error });
  }
}

export function read(text: string): string {
  try {
    return decodeURIComponent(text);
  } catch {
    throw new URIError('bad text');
  }
}

export function find(text: string): string | undefined {
  try {
    return text.trim();
  } catch (error) {
    return String(error);
  }
}

export function quiet(text: string): void {
  try {
    text.trim();
  } catch (error) {
    return;
  }
}

export function later(text: string): () => string {
  try {
    return () => text;
  } catch (error) {
    return () => String(error);
  }
}
