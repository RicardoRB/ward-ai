import os

from flask import Flask, request

app = Flask(__name__)


@app.route("/set")
def set_variable():
    os.putenv("MODE", "fast")
    os.environ.setdefault("LIMIT", str(int(request.args["limit"])))
    return "ok"


# os.putenv("MODE", request.args["mode"])
NOTE = "os.putenv('MODE', request.args['mode'])"
