import requests


def constant():
    return requests.get("https://api.example.com/status", params=request.args)


def checked(url):
    return requests.get(url)
# return requests.get(request.args["url"])
_quoted = 'return requests.get(request.args["url"])'


import httpx


def forward_header(request):
    return httpx.get(request.headers["x-callback"])


async def audit_header(request):
    return httpx.get(request.headers["x-audit"])


async def log_request(request):
    print(request.url)
    requests.post(request.headers["x-audit-url"])


async def check_response(response):
    return response.status_code


class Tracer:
    async def before(self, request):
        httpx.post(request.headers["x-trace"])


client = httpx.Client(event_hooks={"request": [log_request], "response": [check_response]})
async_client = httpx.AsyncClient(event_hooks={"request": [Tracer().before]})
late = httpx.Client()
late.event_hooks["request"].append(forward_header)
late.event_hooks["request"] = [audit_header]
