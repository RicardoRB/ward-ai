loadUser(id)
  .then((user) => loadPosts(user))
  .then((posts) => show(posts));
loadUser(id).then((user) => {
  return loadPosts(user);
});
const text = "a.then(() => b.then(c))";
const quoted = `a.then(() => b.then(c))`;
// a.then(() => b.then(c));
loadUser(id).then((user) => loadPosts(user).then((posts) => show(user, posts)));
