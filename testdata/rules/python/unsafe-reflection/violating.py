from flask import Flask, request

app = Flask(__name__)


class Service:
    def status(self):
        return "up"


@app.route("/call")
def call():
    name = request.args.get("method")
    return getattr(Service(), name)()


@app.route("/set")
def set_field():
    setattr(Service(), request.form["field"], 1)
    return "ok"
