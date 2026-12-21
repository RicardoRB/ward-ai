import sqlite3
from flask import Flask
from flask_login import LoginManager

app = Flask(__name__)
login = LoginManager()
login.login_view = "auth.login"
app.jinja_env.trim_blocks = True
sqlite3.threadsafety = 3


def configure(extra):
    manager = LoginManager()
    manager.session_protection = "strong"
    connection = sqlite3.connect("x")
    connection.row_factory = sqlite3.Row
    return extra
