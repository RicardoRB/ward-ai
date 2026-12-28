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

def encoded(request):
    q = request.GET.copy()
    q["page"] = 2
    return mark_safe("?" + q.urlencode())


def directly(request):
    return mark_safe("?" + request.GET.urlencode())


def through_local(request):
    q = request.GET.copy()
    query = q.urlencode()
    return mark_safe("<a href='?" + query + "'>next</a>")


def build(params):
    return params.urlencode()


def through_helper(request):
    return mark_safe("?" + build(request.GET.copy()))


def formatted(request):
    q = request.GET.copy()
    return mark_safe(f"<a href='?{q.urlencode()}'>next</a>")
