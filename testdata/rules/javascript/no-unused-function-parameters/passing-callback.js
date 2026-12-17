const hook = async (req, done) => {
  throw new Error('rejected by its arity');
};
async function other(req, reply, done) {}
console.log(hook, other);
