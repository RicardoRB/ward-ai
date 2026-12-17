from django.http import HttpResponse

OPTIONS = {"httponly": True}


def login(request, flag):
    response = HttpResponse("ok")
    response.set_cookie("session", "abc", httponly=True)
    response.set_cookie("theme", "dark", httponly=flag)
    response.set_cookie("other", "x", **OPTIONS)
    return response


def words():
    # response.set_cookie("session", "abc")
    return "response.set_cookie('session', 'abc')"
