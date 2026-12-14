import http.server
import sys
import urllib.parse
from pathlib import Path


class Fixtures(http.server.SimpleHTTPRequestHandler):
    def __init__(self, *args, **kwargs):
        super().__init__(*args, directory=str(Path(__file__).parent), **kwargs)

    def do_GET(self):
        url = urllib.parse.urlparse(self.path)
        if url.path == "/l/":
            self.send_response(302)
            self.send_header("Location", urllib.parse.parse_qs(url.query)["uddg"][0])
            self.end_headers()
            return
        if url.path == "/html/":
            self.path = "/search.html"
        super().do_GET()

    def log_message(self, *args):
        pass


http.server.ThreadingHTTPServer(("127.0.0.1", int(sys.argv[1])), Fixtures).serve_forever()
