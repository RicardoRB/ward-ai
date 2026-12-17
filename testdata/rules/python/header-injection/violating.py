from http.server import BaseHTTPRequestHandler
from urllib.parse import parse_qs, urlparse


class Handler(BaseHTTPRequestHandler):
    def do_GET(self):
        query = parse_qs(urlparse(self.path).query)
        target = query["next"][0]
        self.send_response(302)
        self.send_header("Location", target)
        self.send_header("X-Agent", self.headers["User-Agent"])
        self.end_headers()
