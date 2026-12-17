// task.catch((error) => log(error)) in a comment
const note = "task.catch((error) => log(error))";
task.catch((error: unknown) => log(error));
task.catch(() => log("failed"));
task.then(done);
task.catch(handler);
task.then(done, (error: unknown) => log(error));
