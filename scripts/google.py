#!/usr/bin/env python3
"""A Google that is only made up, for a program built with TEST_SERVER (see build.sh). Checks what it is asked.

It gets a folder for its files and the address to listen on, with the port 8099, such as the one of WSL. What happens is
written to stdout. A file named `mode` in that folder changes how it answers: gone, full, busy, slow, refuse, partly, wait or other (another account).
"""
import base64, hashlib, http.server, json, os, re, subprocess, sys, threading, time, urllib.parse

FOLDER, HERE = sys.argv[1:3]
SCOPE = "https://www.googleapis.com/auth/drive.appdata"
lock, codes, refresh, access, waiting = threading.Lock(), {}, set(), {}, {}
os.makedirs(os.path.join(FOLDER, "files"), exist_ok=True)
index = os.path.join(FOLDER, "index.json")
files = json.load(open(index)) if os.path.exists(index) else {}
state = os.path.join(FOLDER, "refresh.json")
if os.path.exists(state): refresh = set(json.load(open(state)))

def mode():
    try: return open(os.path.join(FOLDER, "mode")).read().strip()
    except OSError: return ""
def browse(url):
    """Through a program of Windows, as this may run in WSL, from where the calendar cannot be reached."""
    out = subprocess.run(["curl.exe", "-s", "-w", "\n%{http_code}", url], capture_output=True).stdout.decode()
    page, status = out.rsplit("\n", 1)
    return status, page
def token(n=32): return base64.urlsafe_b64encode(os.urandom(n)).decode().rstrip("=")

class Handler(http.server.BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"
    def log_message(self, *a): pass
    def say(self, status, body=b"", **heads):
        if isinstance(body, dict): body = json.dumps(body, indent=1).encode()
        self.send_response(status)
        self.send_header("Content-Length", str(len(body)))
        for k, v in heads.items(): self.send_header(k, v)
        self.end_headers()
        self.wfile.write(body)
        print(f"{status} {self.command} {self.path.split('?')[0]} {len(body)}", flush=True)
    def wrong(self, status, reason): self.say(status, {"error": {"errors": [{"domain": "global", "reason": reason, "message": reason}], "code": status, "message": reason}})
    def do_GET(self): self.answer(b"")
    do_DELETE = do_GET
    def do_POST(self): self.answer(self.rfile.read(int(self.headers["Content-Length"])))
    do_PUT = do_POST
    def answer(self, body):
        with lock: self.go(body)
    def go(self, body):
        url = urllib.parse.urlsplit(self.path)
        _, host, path = url.path.split("/", 2)
        q = {k: v[0] for k, v in urllib.parse.parse_qs(url.query, strict_parsing=bool(url.query)).items()}
        how = mode()
        if how == "slow": time.sleep(3)
        if host == "accounts.google.com":
            assert path == "o/oauth2/v2/auth" and q["scope"] == SCOPE and q["response_type"] == "code" and q["code_challenge_method"] == "S256"
            assert re.fullmatch(r"http://127\.0\.0\.1:\d+", q["redirect_uri"]) and len(q["state"]) == 43 and q["client_id"] == "test.example"
            self.say(200, b"")
            def back():
                # What others on this computer may try comes first
                for bad in ("/favicon.ico", "/?code=evil&state=wrong", "/?code=evil"): assert browse(q["redirect_uri"] + bad)[0] == "404"
                code = token()
                codes[code] = (q["code_challenge"], q["redirect_uri"])
                if how == "wait": return
                more = {"error": "access_denied"} if how == "refuse" else {"code": code, "scope": SCOPE}
                page = browse(q["redirect_uri"] + "/?" + urllib.parse.urlencode({"state": q["state"], **more}))[1]
                print("browser shows:", re.search(r"<b>(.*?)</b>", page).group(1), "| hint:", q.get("login_hint"), flush=True)
            threading.Thread(target=back).start()
            return
        if host == "oauth2.googleapis.com":
            f = {k: v[0] for k, v in urllib.parse.parse_qs(body.decode(), strict_parsing=True).items()}
            assert path == "token" and self.command == "POST" and f["client_id"] == "test.example" and f["client_secret"] == "test"
            if f["grant_type"] == "authorization_code":
                challenge, back = codes.pop(f["code"])
                assert back == f["redirect_uri"]
                assert base64.urlsafe_b64encode(hashlib.sha256(f["code_verifier"].encode()).digest()).decode().rstrip("=") == challenge
                more = {"refresh_token": "1//" + token()}
                refresh.add(more["refresh_token"])
                json.dump(sorted(refresh), open(state, "w"))
            else:
                assert f["grant_type"] == "refresh_token"
                if how == "gone" or f["refresh_token"] not in refresh: return self.say(400, {"error": "invalid_grant", "error_description": "Token has been expired or revoked."})
                more = {}
            t = token()
            access[t] = time.time() + 3599
            return self.say(200, {"access_token": t, "expires_in": 3599, "scope": "openid" if how == "partly" else SCOPE, "token_type": "Bearer", **more})
        assert host == "www.googleapis.com", host
        if how == "busy": return self.wrong(503, "backendError")
        if how == "gone" or access.get(self.headers.get("Authorization", "")[7:], 0) < time.time(): return self.wrong(401, "authError")
        if path == "drive/v3/about": return self.say(200, {"user": {"emailAddress": "sample@gmail.com", "permissionId": "987" if how == "other" else "0123456789"}})
        if path == "drive/v3/files":
            assert q["spaces"] == "appDataFolder"
            return self.say(200, {"incompleteSearch": False, "files": [{"id": i, "name": n} for i, n in files.items()]})
        if path == "upload/drive/v3/files":
            if how == "full": return self.wrong(403, "storageQuotaExceeded")
            if q.get("uploadType") == "resumable":
                n = token(); waiting[n] = json.loads(body)
                return self.say(200, b"", Location=f"https://www.googleapis.com/upload/drive/v3/files?upload_id={n}")
            if "upload_id" in q: about, data = waiting.pop(q["upload_id"]), body
            else:
                line = re.fullmatch(r"multipart/related; boundary=(\S+)", self.headers["Content-Type"]).group(1).encode()
                first, a, b, last = body.split(b"--" + line)
                assert first == b"" and last == b"--\r\n"
                about, data = json.loads(a.split(b"\r\n\r\n", 1)[1]), b.split(b"\r\n\r\n", 1)[1][:-2]
            assert about["parents"] == ["appDataFolder"]
            i = token()
            open(os.path.join(FOLDER, "files", i), "wb").write(data)
            files[i] = about["name"]
            json.dump(files, open(index, "w"))
            return self.say(200, {"id": i})
        i = path.removeprefix("drive/v3/files/")
        if i not in files: return self.wrong(404, "notFound")
        if self.command == "DELETE":
            del files[i]
            json.dump(files, open(index, "w"))
            return self.say(204)
        assert q == {"alt": "media"}
        self.say(200, open(os.path.join(FOLDER, "files", i), "rb").read())

http.server.ThreadingHTTPServer((HERE, 8099), Handler).serve_forever()
