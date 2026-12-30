// main().catch((error) => log(error)) in a comment
const note = "main().catch((error) => log(error))";

async function main(): Promise<void> {}
main().catch((error: unknown) => log(error));
main().catch(() => log("failed"));
main().then(done);
main().catch(handler);
main().then(done, (error: unknown) => log(error));
main().catch((error, extra) => log(error));
