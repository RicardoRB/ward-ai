from django.http import HttpResponse


def login(request):
    response = HttpResponse("ok")
    response.set_cookie("session", "abc", secure=True)
    return response


def explicit(request):
    response = HttpResponse("ok")
    response.set_cookie("session", "abc", httponly=False)
    return response
