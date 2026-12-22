from flask import Flask, make_response

app = Flask(__name__)
OPTIONS = {"samesite": "Lax"}


@app.route("/login")
def login():
    response = make_response("ok")
    response.set_cookie("session", "abc", samesite="Lax")
    response.set_cookie("theme", "dark", samesite="None", secure=True)
    response.set_cookie("other", "x", **OPTIONS)
    return response


def words():
    # response.set_cookie("session", "abc")
    return "response.set_cookie('session', 'abc')"


@app.route("/logout")
def logout():
    response = make_response("bye")
    response.set_cookie("session", "", expires=0)
    response.set_cookie("theme", "", max_age=0)
    return response
