class Store:
    def save(self, a, b, c, d, e):
        return a


def variadic(a, b, c, d, e, *args, **kwargs):
    return a


def role(name, rawtext, text, lineno, inliner, options=None, content=None):
    return name


def hook(a, b, c, d, e, f):
    return a


def setup(app):
    app.add_role("gh", role)
    app.on("build", callback=hook)
