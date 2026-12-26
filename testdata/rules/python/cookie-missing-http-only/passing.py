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


def logout(request):
    response = HttpResponse("bye")
    response.set_cookie("session", "", expires=0)
    response.set_cookie("theme", "", max_age=0)
    response.set_cookie("remember", "", max_age=0, expires=0)
    return response
