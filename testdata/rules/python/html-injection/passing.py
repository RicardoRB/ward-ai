from django.http import HttpResponse
from django.utils.html import escape, format_html
from django.utils.safestring import mark_safe
from urllib.parse import quote


def greet(request):
    return HttpResponse("<h1>Hello " + escape(request.GET["name"]) + "</h1>")


def banner(request):
    return HttpResponse(format_html("<b>{}</b>", request.GET["banner"]))


def fixed(request):
    return HttpResponse(mark_safe("<b>static</b>"))


def counted(request):
    return HttpResponse(str(int(request.GET["count"])))


def encoded(request):
    return mark_safe("?q=" + quote(request.GET["q"]))
