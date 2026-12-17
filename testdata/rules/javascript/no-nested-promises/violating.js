loadUser(id).then((user) => loadPosts(user).then((posts) => show(posts)));
