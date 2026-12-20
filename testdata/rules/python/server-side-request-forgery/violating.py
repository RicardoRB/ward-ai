import requests


def direct():
    return requests.get(request.args["url"])


def joined():
    return requests.post("http://" + request.form["host"] + "/hook")


def from_view(request):
    return requests.get(request.args["next"])


import httpx


async def audit(request):
    print(request.url)


audited = httpx.Client(event_hooks={"request": [audit]})


def forward_view(request):
    return httpx.get(request.args["target"])


def plain_lambda():
    handler = lambda request: requests.get(request.args["url"])
    return handler


def lambda_in_a_call():
    return register(lambda request: requests.get(request.args["url"]))
