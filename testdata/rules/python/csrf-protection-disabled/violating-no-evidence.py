def csrf_exempt(view):
    return view


@csrf_exempt
def webhook(request):
    return "ok"
