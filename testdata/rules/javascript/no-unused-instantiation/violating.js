new Worker("job.js");
export function build() {
  try {
    schedule(() => {
      new Widget();
    });
  } catch {
    new Widget();
  }
}
