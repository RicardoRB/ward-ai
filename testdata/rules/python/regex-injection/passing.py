import re
from flask import Flask, request

app = Flask(__name__)


@app.route("/search")
def search():
    pattern = re.escape(request.args.get("q"))
    return str(re.search(pattern, "some text"))


@app.route("/subject")
def subject():
    return str(re.search("fixed", request.args["text"]))


@app.route("/words")
def words():
    # re.search(request.args["q"], "text")
    return "re.search(request.args['q'], 'text')"
