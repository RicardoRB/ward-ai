from urllib.parse import urlparse
from flask import redirect, request
from django.http import HttpResponseRedirect
from django.utils.http import url_has_allowed_host_and_scheme


def go():
    target = request.args.get("next")
    return redirect(target)


def go_django(request):
    return HttpResponseRedirect(request.GET["next"])


def go_before_query():
    target = request.args.get("next")
    return redirect(target + "?done=1")


def go_f_before_query():
    target = request.args.get("next")
    return redirect(f"{target}?done=1")


def go_through_helper(request):
    return redirect(host_and_query(request))


def host_and_query(request):
    return request.args.get("next") + "?done=1"


def go_plain_tail(request):
    tail = request.args.get("tail")
    return redirect(tail + "/more?x=1")


def accepts_anything(url):
    return url.startswith("/")


def returns_true_early(url):
    if url.startswith("/"):
        return True
    parsed = urlparse(url)
    if parsed.netloc:
        return False
    return True


def go_guarded_by_a_function_that_checks_nothing_about_the_host():
    target = request.args.get("next")
    if target and accepts_anything(target):
        return redirect(target)
    return redirect("/")


def go_guarded_by_a_function_that_returns_true_early():
    target = request.args.get("next")
    if returns_true_early(target):
        return redirect(target)
    return redirect("/")


def go_when_the_guard_does_not_exit():
    target = request.args.get("next")
    if not relative_only(target):
        print("rejected")
    return redirect(target)


def go_with_another_value_than_the_checked_one():
    target = request.args.get("next")
    other = request.args.get("other")
    if relative_only(target):
        return redirect(other)
    return redirect("/")


def go_after_the_value_is_changed():
    target = request.args.get("next")
    if relative_only(target):
        target = request.args.get("other")
        return redirect(target)
    return redirect("/")


def relative_only(url):
    parsed = urlparse(url)
    if parsed.netloc:
        return False
    return parsed.path.startswith("/")


def go_checked_for_another_value(request):
    nxt = request.GET.get("next")
    other = request.GET.get("other")
    if url_has_allowed_host_and_scheme(other, allowed_hosts={request.get_host()}):
        return redirect(nxt)
    return redirect("/")


def go_when_the_framework_check_does_not_exit(request):
    nxt = request.GET.get("next")
    if not url_has_allowed_host_and_scheme(nxt, allowed_hosts={request.get_host()}):
        print("rejected")
    return redirect(nxt)


def go_after_the_checked_value_is_changed(request):
    nxt = request.GET.get("next")
    if url_has_allowed_host_and_scheme(nxt, allowed_hosts={request.get_host()}):
        nxt = request.GET.get("other")
        return redirect(nxt)
    return redirect("/")


def go_checked_by_keyword_for_another_value(request):
    nxt = request.GET.get("next")
    other = request.GET.get("other")
    if not url_has_allowed_host_and_scheme(url=other, allowed_hosts=None):
        return redirect("/")
    return redirect(nxt)


def go_checked_by_a_keyword_the_check_does_not_have(request):
    nxt = request.GET.get("next")
    if not url_has_allowed_host_and_scheme("/home", allowed_hosts=nxt):
        return redirect("/")
    return redirect(nxt)


def go_checked_by_an_unknown_function_with_keyword(request):
    nxt = request.GET.get("next")
    if not unknown_check(url=nxt):
        return redirect("/")
    return redirect(nxt)


def go_before_the_negated_check(request):
    nxt = request.GET.get("next")
    response = redirect(nxt)
    if not url_has_allowed_host_and_scheme(nxt, allowed_hosts=None):
        return redirect("/")
    return response


def go_fallback_to_another_tainted_value(request):
    nxt = request.GET.get("next")
    other = request.GET.get("other")
    if not url_has_allowed_host_and_scheme(nxt, allowed_hosts=None):
        nxt = other
    return redirect(nxt)


def go_fallback_assigns_another_variable(request):
    nxt = request.GET.get("next")
    safe = "/"
    if not url_has_allowed_host_and_scheme(nxt, allowed_hosts=None):
        safe = "/home"
    return redirect(nxt)


def go_assignment_under_a_guard_that_is_not_negated(request):
    nxt = request.GET.get("next")
    if url_has_allowed_host_and_scheme(nxt, allowed_hosts=None):
        nxt = "/"
    return redirect(nxt)


def go_else_path_reassigns_tainted_data(request):
    nxt = request.GET.get("next")
    if not url_has_allowed_host_and_scheme(nxt, allowed_hosts=None):
        nxt = "/"
    else:
        nxt = request.GET.get("again")
    return redirect(nxt)


def go_fallback_then_tainted_again(request):
    nxt = request.GET.get("next")
    if not url_has_allowed_host_and_scheme(nxt, allowed_hosts=None):
        nxt = "/"
    nxt = request.GET.get("again")
    return redirect(nxt)


def go_nested_fallback_is_request_data(request):
    target = request.GET.get("next")
    if not url_has_allowed_host_and_scheme(url=target, allowed_hosts={request.get_host()}):
        target = request.META.get("HTTP_REFERER")
        if not url_has_allowed_host_and_scheme(url=target, allowed_hosts={request.get_host()}):
            target = request.GET.get("other")
    return redirect(target)


def go_nested_guard_checks_another_name(request):
    target = request.GET.get("next")
    other = request.GET.get("other")
    if not url_has_allowed_host_and_scheme(url=target, allowed_hosts={request.get_host()}):
        target = request.META.get("HTTP_REFERER")
        if not url_has_allowed_host_and_scheme(url=other, allowed_hosts={request.get_host()}):
            target = "/"
    return redirect(target)


def go_nested_guard_is_not_negated(request):
    target = request.GET.get("next")
    if not url_has_allowed_host_and_scheme(url=target, allowed_hosts={request.get_host()}):
        target = request.META.get("HTTP_REFERER")
        if url_has_allowed_host_and_scheme(url=target, allowed_hosts={request.get_host()}):
            target = "/"
    return redirect(target)


def go_truthy_check_on_another_name(request):
    target = request.GET.get("next")
    other = request.GET.get("other")
    if other and not url_has_allowed_host_and_scheme(url=target, allowed_hosts={request.get_host()}):
        target = "/"
    return redirect(target)


def go_guard_is_not_negated_with_truthy_check(request):
    target = request.GET.get("next")
    if target and url_has_allowed_host_and_scheme(url=target, allowed_hosts={request.get_host()}):
        target = "/"
    return redirect(target)


def go_truthy_and_negated_guard_with_a_tainted_fallback(request):
    target = request.GET.get("next")
    if target and not url_has_allowed_host_and_scheme(url=target, allowed_hosts={request.get_host()}):
        target = request.GET.get("other")
    return redirect(target)


def go_truthy_and_negated_guard_in_three_parts(request):
    target = request.GET.get("next")
    if target and request.method == "GET" and not url_has_allowed_host_and_scheme(url=target, allowed_hosts={request.get_host()}):
        target = "/"
    return redirect(target)


def go_truthy_or_guard_not_negated(request):
    target = request.GET.get("next")
    if target or url_has_allowed_host_and_scheme(url=target, allowed_hosts={request.get_host()}):
        target = "/"
    return redirect(target)


def go_group_without_the_name(request):
    target = request.GET.get("next")
    other = request.GET.get("other")
    if (other or request.accepts("text/html")) and not url_has_allowed_host_and_scheme(url=target, allowed_hosts=set()):
        target = "/"
    return redirect(target)


def go_group_that_needs_the_name_and_more(request):
    target = request.GET.get("next")
    if (target and request.accepts("text/html")) and not url_has_allowed_host_and_scheme(url=target, allowed_hosts=set()):
        target = "/"
    return redirect(target)


def go_group_or_negated_guard_with_a_tainted_fallback(request):
    target = request.GET.get("next")
    if (target or request.accepts("text/html")) and not url_has_allowed_host_and_scheme(url=target, allowed_hosts=set()):
        target = request.GET.get("other")
    return redirect(target)


def go_group_and_guard_that_is_not_negated(request):
    target = request.GET.get("next")
    if (target or request.accepts("text/html")) and url_has_allowed_host_and_scheme(url=target, allowed_hosts=set()):
        target = "/"
    return redirect(target)


def go_group_or_guard_that_is_not_negated(request):
    target = request.GET.get("next")
    if (target or request.accepts("text/html")) or url_has_allowed_host_and_scheme(url=target, allowed_hosts=set()):
        target = "/"
    return redirect(target)


from flask import abort

ALLOWED_TARGETS = ("/home", "/mail")
MENU = {"home": "/home", "mail": "/mail"}


def mixed_targets(extra):
    return ("/inbox", extra)


def go_member_of_a_list_from_the_request():
    allowed = request.args.getlist("allowed")
    target = request.args.get("next")
    if target in allowed:
        return redirect(target)  # <-
    return redirect("/")


def go_member_of_a_function_that_returns_its_argument():
    target = request.args.get("next")
    if target in mixed_targets(target):
        return redirect(target)  # <-
    return redirect("/")


def go_member_or_anything():
    target = request.args.get("next")
    if target in ALLOWED_TARGETS or target:
        return redirect(target)  # <-
    return redirect("/")


def go_rejected_only_when_both_hold():
    target = request.args.get("next")
    if target not in ALLOWED_TARGETS and request.args.get("strict"):
        abort(400)
    return redirect(target)  # <-


def go_rejected_without_leaving():
    target = request.args.get("next")
    if target not in ALLOWED_TARGETS:
        print("unknown target")
    return redirect(target)  # <-


def go_lookup_with_a_default_from_the_request():
    page = request.args.get("page")
    fallback = request.args.get("fallback")
    return redirect(MENU.get(page, fallback))  # <-


def go_lookup_of_the_request_itself():
    page = request.args.get("page")
    return redirect(request.args.get("back", MENU.get(page)))  # <-
