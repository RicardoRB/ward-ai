import flask
from flask import Flask, current_app

app = Flask(__name__)
app.secret_key = "literal"
app.config["SECRET_KEY"] = "literal"
app.config["SESSION_COOKIE_SECURE"] = False
app.config.update(SESSION_COOKIE_HTTPONLY=False)
current_app.config["SECRET_KEY"] = "literal"


def create_app():
    application = flask.Flask(__name__)
    application.secret_key = "dev"
    return application


def init_app(app: Flask):
    app.secret_key = "x"


def configure(app):
    app.config["SESSION_COOKIE_SECURE"] = False
    app.secret_key = "dev"
    app.config.update(SESSION_COOKIE_HTTPONLY=False)


def from_factory():
    built = make_application()
    built.secret_key = "dev"


class Server(Flask):
    pass


server = Server(__name__)
server.secret_key = "dev"


def wire(web: "Flask"):
    web.secret_key = "dev"
