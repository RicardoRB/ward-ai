task.catch((error) => log(error));
task.catch(function (error) {
  log(error);
});
task.then(done, (error) => log(error));
task.catch(error => log(error));
