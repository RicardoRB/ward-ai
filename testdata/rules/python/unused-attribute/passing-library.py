from __future__ import annotations

import sqlite3
from threading import Thread
from typing import TYPE_CHECKING, Optional
from flask import Flask
from flask_login import LoginManager

if TYPE_CHECKING:
    from httpx import Client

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


class Caller:
    def __init__(self, first: "Client", second: Optional["Client"], third: "Optional[Client]",
                 fourth: "sqlite3.Cursor | None", fifth: None | Client):
        self._first = first
        self._second = second
        self._third = third
        self._fourth = fourth
        self._fifth = fifth
        self._sixth: "Client" = make_client()

    def start(self):
        self._first.timeout = 1
        self._second.timeout = 1
        self._third.timeout = 1
        self._fourth.arraysize = 10
        self._fifth.timeout = 1
        self._sixth.timeout = 1


class Model(Base):
    pass


def adapt(config, model: Model):
    config.verbose = True
    model.table_name = "x"
    Model.ordering = "id"


class Plugin(flask.views.View):
    pass


Plugin.decorators_list = []
Plugin().extra = True
