import sqlite3
import threading
from contextvars import ContextVar

import app_settings
from engine_pool import pool


def open_store(g):
    g.db = sqlite3.connect("store.db")
    g.db.row_factory = sqlite3.Row
    return g.db


class Store:
    pass


def open_shared(store: Store):
    store.db = sqlite3.connect("store.db")
    store.db.row_factory = sqlite3.Row
    return store.db


def tune(conn: sqlite3.Connection, other: "sqlite3.Connection | None" = None):
    conn.row_factory = sqlite3.Row
    if other is not None:
        other.row_factory = sqlite3.Row


def tune_annotated():
    cursor: sqlite3.Cursor = make_cursor()
    cursor.arraysize = 10


def narrowed(value, flag):
    if isinstance(value, threading.Thread):
        value.daemon = True
    if flag and isinstance(value, threading.Thread):
        value.daemon = True
    if isinstance(value, (threading.Thread, threading.Timer)):
        value.daemon = True


def entered():
    with sqlite3.connect("x") as conn:
        conn.row_factory = sqlite3.Row


def handled(run):
    try:
        run()
    except sqlite3.Error as error:
        error.handled = True
    try:
        run()
    except ValueError as problem:
        problem.handled = True
    try:
        run()
    except (ValueError, sqlite3.Error) as problem:
        problem.seen = True


def configure(config):
    config.verbose = True
    config.nested.verbose = True
    make_thing().verbose = True
    registry["main"].verbose = True
    pool.acquire().verbose = True
    app_settings.current.verbose = True


class Session:
    pass


def reused(conn: Session, thread):
    thread.daemon = True


ContextVar("x").label = "x"
