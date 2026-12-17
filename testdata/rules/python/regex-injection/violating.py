import re
from flask import Flask, request

app = Flask(__name__)


@app.route("/search")
def search():
    pattern = request.args.get("q")
    return str(re.search(pattern, "some text"))


@app.route("/compile")
def compile_it():
    return re.compile(request.form["rx"])
