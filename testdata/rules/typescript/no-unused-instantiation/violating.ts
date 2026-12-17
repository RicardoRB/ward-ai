new Worker("job.js");
export function build(): void {
  try {
    schedule(() => {
      new Widget();
    });
  } catch {
    new Widget();
  }
}
