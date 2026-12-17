from flask import Flask, request

app = Flask(__name__)


class Service:
    def status(self):
        return "up"


ALLOWED = ("status",)


@app.route("/call")
def call():
    name = request.args.get("method")
    if name not in ALLOWED:
        return "unknown", 404
    return getattr(Service(), name)()


@app.route("/fixed")
def fixed():
    return getattr(Service(), "status")()


# getattr(Service(), request.args["m"])
NOTE = "getattr(Service(), request.args['m'])"


@app.route("/fallback")
def fallback():
    name = request.args.get("method", "status")
    if name not in ("status", "state"):
        name = "status"
    return getattr(Service(), name)()


@app.route("/mapped")
def mapped():
    name = request.args.get("field")
    if Service.__mapper__.has_property(name):
        return getattr(Service, name)()
    return "unknown"
