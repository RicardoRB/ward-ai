def db(request):
    request.addfinalizer(close)
