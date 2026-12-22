import sqlite3
from threading import Thread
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


class Store:
    cursor: sqlite3.Cursor

    def __init__(self, path):
        self._conn = sqlite3.connect(path)
        self._conn.row_factory = sqlite3.Row
        self._app = Flask(__name__)
        self._app.config = {}
        self._login: LoginManager = make_login()
        self._login.login_view = "auth.login"
        self.cursor.arraysize = 10


class Runner:
    def __init__(self, thread: Thread, cursor: sqlite3.Cursor):
        self._thread = thread
        self._rows = cursor

    def start(self):
        self._thread.daemon = True
        self._rows.arraysize = 10
