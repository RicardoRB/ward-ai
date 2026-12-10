// A browser file reads window and has no server framework: its fetch runs in the page.
export async function load() {
  return fetch(decodeURIComponent(window.location.hash.slice(1)));
}

export async function search() {
  const target = document.referrer;
  return fetch(target);
}
