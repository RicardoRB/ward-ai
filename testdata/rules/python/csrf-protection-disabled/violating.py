from django.views.decorators.csrf import csrf_exempt
from flask import Flask
from flask_wtf.csrf import CSRFProtect

app = Flask(__name__)
csrf = CSRFProtect(app)
app.config["WTF_CSRF_CHECK_DEFAULT"] = False


@csrf_exempt
def webhook(request):
    return "ok"


@csrf.exempt
def hook():
    return "ok"


urlpatterns = [csrf_exempt(webhook)]
