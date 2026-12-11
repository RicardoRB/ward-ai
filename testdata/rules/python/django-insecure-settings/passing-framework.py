import flask


class BaseConfig:
    SECRET_KEY = "dev-only-value"
    DEBUG = True
    SESSION_COOKIE_SECURE = False


app = flask.Flask(__name__)
app.config["TESTING"] = True
SECRET_KEY = "another"
