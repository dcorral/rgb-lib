#!/usr/bin/env python3
"""Serves the page, runs driver commands for the page, starts Firefox with a fresh profile. Usage: serve.py <scenario> [stop=read]"""
import http.server, json, os, subprocess, sys, tempfile, threading, time, urllib.parse, shutil
os.chdir(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..'))
s = sys.argv[1]; extra = '&' + sys.argv[2] if len(sys.argv) > 2 else ''
page = 'roundtrip/index.html'
done = threading.Event(); result = []; log = open(f'logs/{s}-browser.log', 'w')
class H(http.server.SimpleHTTPRequestHandler):
    def log_message(self, *a): pass
    def end_headers(self): self.send_header('Cache-Control', 'no-store'); super().end_headers()
    def reply(self, b): self.send_response(200); self.send_header('Content-Length', str(len(b))); self.end_headers(); self.wfile.write(b)
    def do_POST(self):
        body = self.rfile.read(int(self.headers.get('Content-Length') or 0)); u = urllib.parse.urlparse(self.path); q = dict(urllib.parse.parse_qsl(u.query))
        if u.path == '/log': log.write(time.strftime('%T ') + body.decode() + '\n'); log.flush()
        elif u.path == '/save': open(q['f'], 'wb').write(body)
        elif u.path == '/done': result.append(body.decode()); done.set()
        elif u.path == '/driver':
            r = subprocess.run(['driver/target/debug/driver'] + json.loads(body), capture_output=True, text=True)
            log.write(f'driver {json.loads(body)[0]} rc={r.returncode}\n' + (r.stderr if r.returncode else '')); log.flush()
            val = [l[4:] for l in r.stdout.splitlines() if l.startswith('OUT ')]
            return self.reply(json.dumps({'rc': r.returncode, 'val': val[0] if val else None, 'out': r.stderr}).encode())
        self.reply(b'{}')
srv = http.server.ThreadingHTTPServer(('127.0.0.1', 0), H); threading.Thread(target=srv.serve_forever, daemon=True).start()
prof = tempfile.mkdtemp(dir='.', prefix='profile-')
ff = subprocess.Popen([os.environ.get('FIREFOX', 'firefox'), '--headless', '--no-remote', '--profile', os.path.abspath(prof), f'http://127.0.0.1:{srv.server_port}/{page}?s={s}{extra}'], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
ok = done.wait(240); ff.terminate(); ff.wait(); shutil.rmtree(prof, ignore_errors=True)
print(s, 'browser', result[0] if ok else 'timeout'); sys.exit(0 if result == ['ok'] else 1)
