from http.server import BaseHTTPRequestHandler
from urllib.parse import parse_qs, quote, urlparse


class Handler(BaseHTTPRequestHandler):
    def do_GET(self):
        query = parse_qs(urlparse(self.path).query)
        target = query["next"][0]
        self.send_response(302)
        self.send_header("Location", quote(target))
        self.send_header("Content-Length", str(int(self.headers["Content-Length"])))
        self.send_header("X-Mode", "fixed")
        self.end_headers()
