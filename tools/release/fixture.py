"""Local GitHub release fixture and end-to-end destructive tests on a NEW scratch installation."""
import argparse, http.server, json, os, re, subprocess, threading, sys, shutil, hashlib, time
from pathlib import Path
from contextlib import contextmanager
@contextmanager
def fixture():
    class Handler(http.server.BaseHTTPRequestHandler):
        def do_GET(self):
            directory,tag=self.server.release
            self.server.asked.append(self.path.rsplit("/",1)[-1])
            fault=self.server.fault
            # Only a feed started with --serve is told its faults from outside.
            if self.server.control and self.path.startswith("/fault/"):
                self.server.fault=self.path[7:]
                self.server.cuts=0
                self.send_response(204)
                self.end_headers()
                return
            if fault in ("403","503"):
                self.send_error(int(fault))
                return
            if self.path=="/repos/local/openmercs/releases/latest":
                data=json.dumps({"tag_name":"v"+tag,"draft":False,"prerelease":False,"assets":[{"name":f.name,
                    "browser_download_url":self.server.url+"/assets/"+f.name} for f in directory.iterdir() if f.is_file()]}).encode()
            elif self.path.startswith("/assets/") and self.path in {"/assets/"+p.name for p in directory.iterdir() if p.is_file()}:
                path=directory/self.path[8:]
                if path.suffix==".pack" and fault in ("","slow","cut","stall") or fault=="short" and path.suffix==".json":
                    self.part(path,fault)
                    return
                if self.server.fault=="interrupt" and path.suffix==".pack":
                    self.send_response(200)
                    self.send_header("Content-Length",str(path.stat().st_size))
                    self.end_headers()
                    self.wfile.write(b"short")
                    self.close_connection=True
                    return
                if self.server.fault!=path.suffix:
                    self.send_response(200)
                    self.send_header("Content-Length",str(path.stat().st_size))
                    self.end_headers()
                    with path.open("rb") as stream:
                        shutil.copyfileobj(stream,self.wfile)
                    return
                data=path.read_bytes()
                data=bytes([data[0]^1])+data[1:]
            else:
                self.send_error(404)
                return
            self.send_response(200)
            self.send_header("Content-Length",str(len(data)))
            self.end_headers()
            self.wfile.write(data)
        def part(self,path,fault):
            """A pack from wherever the last attempt ended, as GitHub gives it."""
            size=path.stat().st_size
            if fault=="short":
                size//=2
            begin=int((re.fullmatch(r"bytes=(\d+)-",self.headers.get("Range") or "") or [0,0])[1])
            self.server.resumed=max(self.server.resumed,begin)
            self.send_response(206 if begin else 200)
            if begin:
                self.send_header("Content-Range",f"bytes {begin}-{size-1}/{size}")
            self.send_header("Content-Length",str(size-begin))
            self.end_headers()
            # Three connections in a row break off two thirds of the way.
            end=size
            if fault=="cut" and self.server.cuts<3:
                self.server.cuts+=1
                end=begin+(end-begin)*2//3
            step=max(1<<16,size//400)
            with path.open("rb") as stream:
                stream.seek(begin)
                for at in range(begin,end,step):
                    while self.server.fault=="stall":
                        time.sleep(.05)
                    self.wfile.write(stream.read(min(step,end-at)))
                    if fault in ("slow","stall"):
                        time.sleep(.02)
            self.close_connection=True
        def log_message(self,*args):
            pass
    class Server(http.server.ThreadingHTTPServer):
        def handle_error(self,request,address):
            # A client that was stopped on purpose has hung up.
            if not isinstance(sys.exc_info()[1],ConnectionError):
                super().handle_error(request,address)
    with Server(("127.0.0.1",0),Handler) as endpoint:
        endpoint.url="http://127.0.0.1:"+str(endpoint.server_port)
        endpoint.fault=""
        endpoint.control=False
        endpoint.asked=[]
        endpoint.cuts=endpoint.resumed=0
        worker=threading.Thread(target=endpoint.serve_forever,daemon=True)
        worker.start()
        try:
            yield endpoint
        finally:
            endpoint.shutdown()
            worker.join()
def exercise(setup,a,b,root,real,target="windows-x64"):
    env=dict(os.environ,MERCS_JOYSTICKS="off",MERCS_PAD="off")
    def run(*cmd,code=0):
        p=subprocess.run(cmd,env=env,timeout=600,capture_output=True,text=True,errors="replace")
        print(cmd[1:],p.returncode,p.stdout.strip(),p.stderr.strip(),flush=True)
        if p.returncode!=code:
            raise RuntimeError(f"expected {code}, got {p.returncode}")
        return p.stdout.strip()
    def state():
        return json.loads((root/"current.json").read_text())
    def folder():
        return root/state()["active"]
    def exe(name="update"):
        return folder()/("mercs-"+name+(".exe" if os.name=="nt" else ""))
    def version(package):
        return json.loads((package/(target+".json")).read_bytes())["version"]
    if root.exists():
        raise ValueError("use a fresh isolated folder")
    # A missing package cannot reserve the final installation name.
    run(setup,"install",root.parent/"absent-package",root,code=1)
    assert not root.exists()
    run(setup,"install",a,root)
    first=state()
    run(exe(),"verify")
    marker=root/"preserve.career"
    marker.write_text("keep")
    with fixture() as server:
        env["OPENMERCS_FIXTURE"]=server.url
        server.release=(b,version(b))
        for fault in (".sig",".pack","interrupt"):
            server.fault=fault
            run(exe(),"check",code=1)
            assert state()==first
        server.fault=""
        approved=run(exe(),"check",code=10).split()[1]
        assert len(approved)==64 and state()==first
        run(exe(),"apply","00"*32,code=1)
        if real:
            run(exe("launcher"),"--update")
        else:
            previous_feed=env.pop("OPENMERCS_FIXTURE")
            assert approved in run(exe(),"check",code=10)
            if os.name=="nt":
                for name in ("game.lock","host.lock"):
                    with (folder()/name).open("ab") as f:
                        run(exe(),"apply",approved,code=1)
            run(exe(),"apply",approved)
            env["OPENMERCS_FIXTURE"]=previous_feed
        assert state()["previous"]==first["active"] and state()["pending"]
        run(exe(),"verify")
        run(exe(),"rollback")
        assert state()["active"]==first["active"]
        run(exe(),"check",code=1)
        run(exe(),"verify")
        server.release=(a,version(a))
        (folder()/"version.txt").write_text("broken")
        run(exe(),"verify",code=1)
        run(root/exe().name,"repair",a)
        run(exe(),"health")
        run(exe(),"verify")
        if os.name=="nt":
            with (folder()/"launcher.lock").open("ab"):
                run(root/exe().name,"remove",code=1)
            run(exe(),"verify")
        unrelated=folder()/"user-note.txt"
        unrelated.write_text("keep")
        run(root/exe().name,"remove")
        assert unrelated.read_text()=="keep"
        assert marker.read_text()=="keep"
        run(setup,"install",a,root)
        run(exe(),"verify")
        run(root/exe().name,"remove")
        assert marker.read_text()=="keep" and unrelated.read_text()=="keep"
    print("PASS: install, signature, digest, truncation, consent, offline switch, rollback, replay rejection, local repair, health, remove, reinstall, preservation")
if __name__=="__main__":
    if sys.argv[1:2]==["--serve"]:
        # Until standard input ends: its address on the first line.
        with fixture() as server:
            directory=Path(sys.argv[2])
            meta=json.loads(next(directory.glob("*-x64.json")).read_bytes())
            server.release=(directory,meta["version"])
            server.control=True
            print(server.url,flush=True)
            sys.stdin.read()
        sys.exit()
    p=argparse.ArgumentParser()
    for key in ("setup","a","b","root"):
        p.add_argument(key,type=Path)
    p.add_argument("--real",action="store_true")
    p.add_argument("--target",default="windows-x64")
    exercise(**vars(p.parse_args()))
