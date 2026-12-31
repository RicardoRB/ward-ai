loadUser(id).then((user) => loadPosts(user).then((posts) => show(posts)));
loadUser(id).then((user) => loadPosts(user).then(function (user) { return show(user); }));
