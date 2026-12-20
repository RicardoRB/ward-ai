import flask as f
from flask import current_app as running


def configure():
    f.current_app.secret_key = "literal"
    f.current_app.config["SESSION_COOKIE_SECURE"] = False
    running.config["SECRET_KEY"] = "literal"
