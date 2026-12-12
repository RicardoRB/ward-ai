from django.views.decorators.csrf import csrf_protect, requires_csrf_token
from flask import Flask
from flask_wtf.csrf import CSRFProtect

app = Flask(__name__)
csrf = CSRFProtect(app)
app.config["WTF_CSRF_CHECK_DEFAULT"] = True


@csrf_protect
def form(request):
    return "ok"


@requires_csrf_token
def page(request):
    return "ok"


# @csrf_exempt
NOTE = "@csrf_exempt"
