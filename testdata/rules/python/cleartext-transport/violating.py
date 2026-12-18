import http.client
from http.client import HTTPConnection

import websockets

first = http.client.HTTPConnection("api.example.org")
second = HTTPConnection("api.example.org", 8080)


async def stream():
    return await websockets.connect("ws://feed.example.org/stream")
