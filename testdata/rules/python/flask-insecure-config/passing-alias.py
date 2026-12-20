import flask as f
import other as flask
from flask import current_app as running


def configure(other):
    f.current_app.secret_key = other.read()
    flask.current_app.secret_key = "test-value"
    running.config["SESSION_COOKIE_SECURE"] = True
