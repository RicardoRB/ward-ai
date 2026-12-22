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


class Settings:
    secret_key = ""


settings = Settings()
settings.secret_key = "test-value"
app_settings = Settings()
app_settings.config["SECRET_KEY"] = "test-value"


def tune(config, conf: Settings):
    config.secret_key = "test-value"
    conf.secret_key = "test-value"
