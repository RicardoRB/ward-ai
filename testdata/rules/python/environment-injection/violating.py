import os

from flask import Flask, request

app = Flask(__name__)


@app.route("/set")
def set_variable():
    os.putenv("MODE", request.args.get("mode"))
    os.environ.setdefault("HOME", request.args["home"])
    return "ok"
