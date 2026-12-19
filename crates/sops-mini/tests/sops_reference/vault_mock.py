# crates/sops-mini/tests/sops_reference/vault_mock.py
#
# Fake of the OpenBao / Vault Transit API, used only to let the real sops write reference files with
# `hc_vault` metadata. It does NO cryptography: the "ciphertext" is the base64 of "<key name>:<plaintext>".
# The Rust tests embed the same scheme (tests/e2e/vault_mock.rs).
#
# Usage: python3 vault_mock.py <port> <token>
import base64, json, sys
from http.server import BaseHTTPRequestHandler, HTTPServer

TOKEN = sys.argv[2] if len(sys.argv) > 2 else "test-token"

class Handler(BaseHTTPRequestHandler):
    def log_message(self, *args):
        sys.stderr.write("%s %s\n" % (self.command, self.path))
    def reply(self, code, body):
        data = json.dumps(body).encode()
        self.send_response(code)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)
    def do_GET(self):
        self.reply(404, {"errors": []})
    def do_PUT(self):
        self.do_POST()
    def do_POST(self):
        if self.headers.get("X-Vault-Token") != TOKEN:
            return self.reply(403, {"errors": ["permission denied"]})
        length = int(self.headers.get("Content-Length", 0))
        body = json.loads(self.rfile.read(length) or b"{}")
        parts = self.path.strip("/").split("/")
        # /v1/<engine...>/<encrypt|decrypt>/<key>
        if len(parts) < 4 or parts[0] != "v1":
            return self.reply(404, {"errors": ["no handler"]})
        action, key = parts[-2], parts[-1]
        if action == "encrypt":
            plaintext = body["plaintext"]
            ciphertext = "vault:v1:" + base64.b64encode((key + ":" + plaintext).encode()).decode()
            return self.reply(200, {"data": {"ciphertext": ciphertext}})
        if action == "decrypt":
            raw = base64.b64decode(body["ciphertext"][len("vault:v1:"):]).decode()
            owner, plaintext = raw.split(":", 1)
            if owner != key:
                return self.reply(400, {"errors": ["cipher: message authentication failed"]})
            return self.reply(200, {"data": {"plaintext": plaintext}})
        return self.reply(404, {"errors": ["no handler"]})

HTTPServer(("127.0.0.1", int(sys.argv[1])), Handler).serve_forever()
