from flask import request, session


def pick():
    session[request.args["field"]] = "yes"


def copy_over():
    session[request.args["field"]] = request.form["value"]


def django_view(request):
    request.session[request.GET["key"]] = 1
    request.session.setdefault(request.POST["key"], 0)
