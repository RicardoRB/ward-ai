import http.client

import websockets

secure = http.client.HTTPSConnection("api.example.org")
local = http.client.HTTPConnection("localhost", 8000)
loopback = http.client.HTTPConnection("127.0.0.1")
dynamic = http.client.HTTPConnection(host)


async def stream():
    await websockets.connect("wss://feed.example.org/stream")
    await websockets.connect("ws://localhost:8765")
