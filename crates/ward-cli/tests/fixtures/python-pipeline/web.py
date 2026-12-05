from flask import Flask, request

from files import read_file

app = Flask(__name__)


@app.route("/read")
def read():
    return read_file(request.args.get("file"))
