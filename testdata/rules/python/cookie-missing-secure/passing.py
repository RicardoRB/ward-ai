from flask import Flask, make_response

app = Flask(__name__)
OPTIONS = {"secure": True}


@app.route("/login")
def login():
    response = make_response("ok")
    response.set_cookie("session", "abc", secure=True)
    response.set_cookie("theme", "dark", secure=app.config["SECURE"])
    response.set_cookie("other", "x", **OPTIONS)
    return response


def words():
    # response.set_cookie("session", "abc")
    return "response.set_cookie('session', 'abc')"


def logout(request):
    response = make_response("bye")
    response.set_cookie("session", "", expires=0)
    response.set_cookie("theme", "", max_age=0)
    response.set_cookie("remember", "", max_age=0, expires=0)
    return response
