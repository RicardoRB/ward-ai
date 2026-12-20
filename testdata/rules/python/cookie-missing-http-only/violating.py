from django.http import HttpResponse


def login(request):
    response = HttpResponse("ok")
    response.set_cookie("session", "abc", secure=True)
    return response


def explicit(request):
    response = HttpResponse("ok")
    response.set_cookie("session", "abc", httponly=False)
    return response


def remember(request, lifetime):
    response = HttpResponse("ok")
    response.set_cookie("remember", "abc", max_age=3600)  # <-
    response.set_cookie("remember", "abc", expires=lifetime)  # <-
    response.set_cookie("remember", "abc", max_age=lifetime, expires=1)  # <-
    response.set_cookie("remember", "abc")  # <-
    return response
