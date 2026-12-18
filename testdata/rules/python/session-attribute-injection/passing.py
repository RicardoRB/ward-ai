from flask import request, session


def fixed():
    session["user"] = "admin"


def numeric():
    session["count"] = int(request.args["count"])


def reading():
    return session.get(request.args["field"])


def other(table):
    table[request.args["field"]] = request.form["user"]
