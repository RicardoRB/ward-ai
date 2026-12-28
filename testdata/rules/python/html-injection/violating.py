from django.utils.safestring import mark_safe
from markupsafe import Markup


def greet(request):
    return mark_safe("<h1>Hello " + request.GET["name"] + "</h1>")


def banner(request):
    return Markup(request.GET["banner"])


def note(request):
    return mark_safe(request.POST.get("note"))

def raw_query(request):
    return mark_safe("?" + request.GET["q"])


def partly(request):
    q = request.GET.copy()
    return mark_safe("?" + q.urlencode(safe="<>"))


def beside(request):
    q = request.GET.copy()
    return mark_safe(q.urlencode() + q["name"])


def in_field(request):
    q = request.GET.copy()
    return mark_safe(f"<a href='?{q.urlencode()}'>{q['name']}</a>")


def read_after_encoding(request):
    q = request.GET.copy()
    link = q.urlencode()
    return mark_safe(q["name"] + link)
