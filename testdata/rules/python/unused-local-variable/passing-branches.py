def serve(loader, quiet):
    try:
        handler: object = loader()
    except Exception as failure:
        if quiet:
            error = failure

            def handler(request):
                raise error from None

        else:
            raise
    return handler
