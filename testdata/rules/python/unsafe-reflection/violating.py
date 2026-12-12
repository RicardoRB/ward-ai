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


@app.route("/other")
def other():
    name = request.args.get("method")
    if name not in ("status", "state"):
        name = request.args.get("fallback")
    return getattr(Service(), name)()


@app.route("/unmapped")
def unmapped():
    name = request.args.get("method")
    if not Service.mapper.has_property(name):
        return getattr(Service, name)()
    return "mapped"
