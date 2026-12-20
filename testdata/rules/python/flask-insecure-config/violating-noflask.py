import flask


def configure(app):
    app.secret_key = "dev"
