import os

import flask
from flask import Flask
from app.config import Config
from sqlalchemy import create_engine
from settings import options


def configure(app):
    app.config["SESSION_COOKIE_SECURE"] = True
    app.secret_key = os.environ["FLASK_SECRET_KEY"]
    app.config.update(SESSION_COOKIE_HTTPONLY=True)


# app.config["SESSION_COOKIE_SECURE"] = False
_quoted = 'app.config["SESSION_COOKIE_SECURE"] = False'

application = Flask(__name__)
application.secret_key = os.environ["SECRET"]

engine = create_engine("sqlite://")
engine.secret_key = "test-value"
engine.config["SECRET_KEY"] = "test-value"
options.secret_key = "test-value"
options.config["SESSION_COOKIE_SECURE"] = False


def prepare(config: Config):
    config.secret_key = "test-value"
    config.config.update(SESSION_COOKIE_HTTPONLY=False)


import settings
import settings as flask_settings


def chained_on_other_roots():
    settings.current_app.secret_key = "test-value"
    settings.current_app.config["SECRET_KEY"] = "test-value"
    flask_settings.current_app.config.update(SESSION_COOKIE_SECURE=False)
    settings.flask.current_app.config["SESSION_COOKIE_SECURE"] = False


def chained_with_safe_values():
    flask.current_app.secret_key = os.environ["SECRET"]
    flask.current_app.config["SESSION_COOKIE_SECURE"] = True
    flask.current_app.config.update(SESSION_COOKIE_HTTPONLY=True)


def chained_on_a_local(self):
    self.app.secret_key = "test-value"
    self.current_app.config["SECRET_KEY"] = "test-value"
