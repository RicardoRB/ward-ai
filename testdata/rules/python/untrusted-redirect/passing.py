from urllib.parse import urlencode, urljoin, urlparse

from django.urls import reverse
from django.utils.http import url_has_allowed_host_and_scheme
from django.http import HttpResponseRedirect
from flask import abort, redirect, request, url_for


def go():
    return redirect(url_for("home"))


def go_known():
    page = request.args.get("page")
    return redirect("/pages/" + str(int(page)))


def go_to_partner():
    back = request.args.get("back")
    return redirect("https://partner.example/start?" + urlencode({"back": back}))


def go_to_step():
    step = request.args.get("step")
    return redirect(reverse("wizard", query={"step": step}))


def referer_query(request):
    parsed = urlparse(request.headers.get("Referer", ""))
    if parsed.query:
        return "?" + parsed.query
    return ""


def go_with_query(request, token):
    url = reverse("checks", args=[token])
    url += referer_query(request)
    return redirect(url)


def go_with_literal_query():
    tail = request.args.get("tail")
    return redirect("/search?q=" + tail)


def go_with_f_query():
    tail = request.args.get("tail")
    return redirect(f"/search?q={tail}&page=2")


def go_with_chained_query():
    tail = request.args.get("tail")
    more = request.args.get("more")
    return redirect("/search?" + tail + "&" + more)


def relative_only(url):
    if not url:
        return False
    parsed = urlparse(url)
    if parsed.netloc:
        return False
    return parsed.path.startswith("/")


def same_host(target):
    own = urlparse(request.host_url)
    joined = urlparse(urljoin(request.host_url, target))
    return joined.scheme in ("http", "https") and own.netloc == joined.netloc


def is_trusted(target):
    return same_host(target) and same_host(target.replace("\\", "/"))


def go_guarded_by_relative_check():
    target = request.args.get("next")
    if target and relative_only(target):
        return redirect(target)
    return redirect("/")


def go_guarded_by_negated_check():
    target = request.args.get("next")
    if not relative_only(target):
        abort(400)
    return redirect(target)


def go_guarded_by_negated_check_in_a_chain():
    target = request.args.get("next")
    if target is None or not is_trusted(target):
        return redirect("/")
    return redirect(target)


def go_guarded_expression():
    if request.args.get("next") and is_trusted(request.args.get("next")):
        return redirect(request.args.get("next"))
    return redirect("/")


def go_guarded_else_branch():
    target = request.args.get("next")
    if not same_host(target):
        return redirect("/")
    else:
        return redirect(target)


def go_checked_by_the_framework(request):
    nxt = request.GET.get("next")
    if url_has_allowed_host_and_scheme(nxt, allowed_hosts={request.get_host()}):
        return redirect(nxt)
    return redirect("/")


def go_checked_by_the_framework_and_more(request):
    nxt = request.GET.get("next")
    if nxt and url_has_allowed_host_and_scheme(nxt, allowed_hosts={request.get_host()}):
        return redirect(nxt)
    return redirect("/")


def go_rejected_by_the_framework(request):
    nxt = request.GET.get("next")
    if not url_has_allowed_host_and_scheme(nxt, allowed_hosts={request.get_host()}):
        return redirect("/")
    return redirect(nxt)


def go_rejected_with_a_raise(request):
    nxt = request.GET.get("next", "")
    if not url_has_allowed_host_and_scheme(nxt, allowed_hosts=None):
        raise ValueError("unsafe")
    return redirect(nxt)


def go_rejected_over_several_lines(request):
    nxt = request.POST.get("next")
    if not url_has_allowed_host_and_scheme(
        nxt,
        allowed_hosts={request.get_host()},
        require_https=request.is_secure(),
    ):
        return redirect("/")
    return redirect(nxt)


def go_rejected_for_a_parameter(request, url):
    if not url_has_allowed_host_and_scheme(url, allowed_hosts={request.get_host()}):
        return redirect("/")
    return redirect(url)


class LoginView:
    def post(self, request):
        nxt = request.POST.get("next")
        if request.method == "POST":
            if not url_has_allowed_host_and_scheme(nxt, allowed_hosts=self.hosts()):
                messages.error(request, "unsafe")
                return redirect("/")
            return redirect(nxt)
        return redirect("/")


def go_rejected_in_a_try(request):
    nxt = request.GET.get("next")
    try:
        if not url_has_allowed_host_and_scheme(nxt, allowed_hosts=None):
            return HttpResponseRedirect("/")
        return HttpResponseRedirect(nxt)
    except KeyError:
        return HttpResponseRedirect("/")


def go_rejected_or_empty(request):
    nxt = request.GET.get("next")
    if not nxt or not url_has_allowed_host_and_scheme(nxt, allowed_hosts=None):
        return redirect("/")
    return redirect(nxt)


def go_rejected_by_keyword(request):
    nxt = request.POST.get("next")
    if not url_has_allowed_host_and_scheme(
        url=nxt,
        allowed_hosts={request.get_host()},
        require_https=request.is_secure(),
    ):
        return redirect("/")
    return redirect(nxt)


def go_checked_by_keyword(request):
    nxt = request.GET["next"]
    if url_has_allowed_host_and_scheme(allowed_hosts=None, url=nxt):
        return redirect(nxt)
    return redirect("/")


def go_fallback_to_a_constant(request):
    nxt = request.GET.get("next")
    if not url_has_allowed_host_and_scheme(nxt, allowed_hosts={request.get_host()}):
        nxt = "/"
    return HttpResponseRedirect(nxt)


def go_fallback_with_keyword(request):
    nxt = request.POST.get("next", "")
    if not url_has_allowed_host_and_scheme(url=nxt, allowed_hosts={request.get_host()}, require_https=request.is_secure()):
        nxt = "/"
    return redirect(nxt)


def go_fallback_over_several_lines(request):
    nxt = request.POST.get("next")
    if not url_has_allowed_host_and_scheme(
        url=nxt,
        allowed_hosts={request.get_host()},
        require_https=request.is_secure(),
    ):
        nxt = "/"
    return redirect(url=nxt)


def go_fallback_to_a_reversed_name(request):
    nxt = request.GET.get("next")
    if not url_has_allowed_host_and_scheme(nxt, allowed_hosts=None):
        nxt = reverse("home")
    return redirect(nxt)


def go_fallback_to_a_setting(request):
    nxt = request.GET.get("next")
    if not url_has_allowed_host_and_scheme(nxt, allowed_hosts=None):
        nxt = settings.LOGIN_REDIRECT_URL
    return redirect(nxt)


def go_nested_fallback(request):
    target = request.GET.get("next")
    if not url_has_allowed_host_and_scheme(url=target, allowed_hosts={request.get_host()}):
        target = request.META.get("HTTP_REFERER")
        if not url_has_allowed_host_and_scheme(url=target, allowed_hosts={request.get_host()}):
            target = "/"
    return HttpResponseRedirect(target)


def go_nested_fallback_positional(request):
    target = request.GET.get("next")
    if not url_has_allowed_host_and_scheme(target, allowed_hosts=None):
        target = request.META.get("HTTP_REFERER")
        if not url_has_allowed_host_and_scheme(target, allowed_hosts=None):
            target = reverse("home")
    return redirect(target)


def go_truthy_and_negated_guard(request):
    target = request.GET.get("next")
    if target and not url_has_allowed_host_and_scheme(url=target, allowed_hosts={request.get_host()}):
        target = "/"
    return HttpResponseRedirect(target) if target else HttpResponse(status=204)


def go_truthy_and_negated_guard_then_redirect(request):
    target = request.GET.get("next")
    if target and not url_has_allowed_host_and_scheme(url=target, allowed_hosts={request.get_host()}):
        target = "/"
    return HttpResponseRedirect(target)


def go_negated_guard_and_truthy(request):
    target = request.GET.get("next")
    if not url_has_allowed_host_and_scheme(url=target, allowed_hosts={request.get_host()}) and target:
        target = settings.LOGIN_REDIRECT_URL
    return redirect(target)


def go_grouped_truthy_and_negated_guard(request):
    target = request.GET.get("next")
    if (target or request.accepts("text/html")) and not url_has_allowed_host_and_scheme(url=target, allowed_hosts=set()):
        target = "/"
    return HttpResponseRedirect(target) if target else HttpResponse(status=204)


def go_grouped_truthy_and_negated_guard_then_redirect(request):
    target = request.GET.get("next")
    if (target or request.accepts("text/html")) and not url_has_allowed_host_and_scheme(url=target, allowed_hosts=set()):
        target = "/"
    return HttpResponseRedirect(target)


def go_grouped_truthy_last_and_negated_guard(request):
    target = request.GET.get("next")
    if (request.accepts("text/html") or target) and not url_has_allowed_host_and_scheme(url=target, allowed_hosts=set()):
        target = "/"
    return redirect(target)


def go_negated_guard_and_grouped_truthy(request):
    target = request.GET.get("next")
    if not url_has_allowed_host_and_scheme(url=target, allowed_hosts=set()) and (target or request.accepts("text/html")):
        target = "/"
    return redirect(target)


def go_grouped_truthy_of_three_and_negated_guard(request):
    target = request.GET.get("next")
    if (request.is_ajax() or target or request.accepts("text/html")) and not url_has_allowed_host_and_scheme(url=target, allowed_hosts=set()):
        target = "/"
    return redirect(target)


ALLOWED_TARGETS = ("/home", "/mail")
MENU = {"home": "/home", "mail": "/mail"}
OPEN_PAGES = frozenset(["/docs", "/faq"])


def allowed_targets():
    return ("/inbox", "/outbox")


def configured_targets():
    return current_app.config["ALLOWED_TARGETS"]


def go_checked_against_a_constant_tuple():
    target = request.args.get("next")
    if target not in ALLOWED_TARGETS:
        abort(400)
    return redirect(target)


def go_member_of_a_constant_set():
    target = request.args.get("next")
    if target in OPEN_PAGES:
        return redirect(target)
    return redirect("/")


def go_member_and_more():
    target = request.args.get("next")
    if target in ALLOWED_TARGETS and request.method == "GET":
        return redirect(target)
    return redirect("/")


def go_rejected_when_empty_or_unknown():
    target = request.args.get("next")
    if not target or target not in ALLOWED_TARGETS:
        abort(400)
    return redirect(target)


def go_member_of_a_function_result():
    target = request.args.get("next")
    if target not in allowed_targets():
        abort(400)
    return redirect(target)


def go_member_of_a_configured_value():
    target = request.args.get("next")
    if target in current_app.config["ALLOWED_TARGETS"]:
        return redirect(target)
    return redirect("/")


def go_member_of_a_setting():
    target = request.args.get("next")
    if target not in settings.ALLOWED_TARGETS:
        abort(400)
    return redirect(target)


def go_lookup_with_a_default():
    page = request.args.get("page")
    return redirect(MENU.get(page, "/home"))


def go_lookup_by_key():
    page = request.args.get("page")
    return redirect(MENU[page])


def go_lookup_without_a_default():
    page = request.args.get("page")
    return redirect(MENU.get(page))
