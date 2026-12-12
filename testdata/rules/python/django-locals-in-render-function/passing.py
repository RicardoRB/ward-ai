from django.shortcuts import render


def view(request):
    title = "x"
    one = render(request, "page.html", {"title": title})
    two = render(request, "page.html", context={"a": locals})
    note = "render(request, 'page.html', locals())"
    # render(request, "page.html", locals())
    return one, two, note
