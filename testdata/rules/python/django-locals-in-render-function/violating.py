from django.shortcuts import render, render_to_response


def view(request):
    title = "x"
    one = render(request, "page.html", locals())
    two = render_to_response("page.html", locals())
    three = render(request, "page.html", context=locals())
    return one, two, three
