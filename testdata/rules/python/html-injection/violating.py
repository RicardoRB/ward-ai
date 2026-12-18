from django.utils.safestring import mark_safe
from markupsafe import Markup


def greet(request):
    return mark_safe("<h1>Hello " + request.GET["name"] + "</h1>")


def banner(request):
    return Markup(request.GET["banner"])


def note(request):
    return mark_safe(request.POST.get("note"))
