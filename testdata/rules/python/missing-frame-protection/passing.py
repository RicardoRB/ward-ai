from django.views.decorators.clickjacking import xframe_options_sameorigin


@xframe_options_sameorigin
def embeddable(request):
    return None
