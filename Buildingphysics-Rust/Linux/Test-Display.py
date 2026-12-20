"""Tiny display protocol fixture for the throw-away Linux VM, never a desktop.
Validates window requests and raw TrueColor stripes at two sizes. No real X server
is on this base image. No X session, display cookies or external connection needed.
"""
import hashlib
import os
from pathlib import Path
import socket
import struct
import subprocess as sp
import sys
import time

def receive(conn, length):
    data = b""
    while len(data)<length:
        part=conn.recv(length-len(data))
        if not part:
            raise EOFError("unexpected client disconnect")
        data+=part
    return data

def packet(fmt,*values):
    return struct.pack("<"+fmt,*values)

def exercise(conn, files=False):
    hello=receive(conn,12)
    assert hello==b"l\x00\x0b\x00"+bytes(8)
    info=bytearray(32)
    info[0:12]=packet("III",1,0x200000,0x1fffff)
    info[18:28]=packet("H8B",65535,1,1,0,0,32,32,8,255)
    screen=bytearray(40)
    screen[:20]=packet("5I",0x115,0x20,0xffffff,0,0)
    screen[20:28]=packet("4H",1470,986,310,210)
    screen[32:36]=packet("I",0x21)
    screen[38:40]=bytes([24,1])
    formats=packet("8B",24,32,32,0,0,0,0,0)
    depth=packet("BBHI",24,0,1,0)
    vis=packet("IBBHIIII",0x21,4,8,256,0xff0000,0xff00,0xff,0)
    info+=formats+screen+depth+vis
    conn.sendall(packet("BBHHH",1,0,11,0,len(info)//4)+info)
    seq=0
    attrs={}
    win=gc=None
    frames=0
    width,height=1440,900
    y=0
    digest=hashlib.sha256()
    present=[]
    while frames<6:
        head=receive(conn,4)
        cmd,op,size=struct.unpack("<BBH",head)
        seq+=1
        assert 1<=size<=65535
        req=head+receive(conn,4*size-4)
        if cmd==16:
            name_len=struct.unpack_from("<H",req,4)[0]
            name=req[8:8+name_len].decode("ascii")
            attrs[name]=300+seq
            conn.sendall(packet("BBHII",1,0,seq,0,attrs[name])+bytes(20))
        elif cmd==101:
            count=req[5]
            keys=[0]*(count*2)
            keys[2*(67-req[4])]=0xffbe
            conn.sendall(packet("BBHI",1,2,seq,len(keys))+bytes(24)+packet("I"*len(keys),*keys))
        elif cmd==1:
            win,root,_,_,w,h=struct.unpack_from("<IIhhHH",req,4)
            assert root==0x115 and win==0x200001 and (w,h)==(width,height)
        elif cmd==18:
            assert struct.unpack_from("<I",req,4)[0]==win
            n=struct.unpack_from("<I",req,20)[0]
            assert ((n*(req[16]//8)+3)//4)+6==size
        elif cmd==55:
            gc=struct.unpack_from("<I",req,4)[0]
            assert gc==0x200002
        elif cmd==8:
            assert size==2 and struct.unpack_from("<I",req,4)[0]==win
        elif cmd==72:
            target,brush,w,h,x0,y0,left,depth=struct.unpack_from("<IIHHhhBB",req,4)
            assert (win,gc,width,0,y,0,24,2)==(target,brush,w,x0,y0,left,depth,op)
            assert len(req)==24+4*w*h and h>0
            digest.update(req[24:])
            y+=h
            if y!=height:
                assert y<height
                continue
            present.append((width,height,digest.hexdigest()))
            frames+=1
            y=0
            digest=hashlib.sha256()
            if frames==1:
                width,height=980,720
                resize=packet("BBHIIIhhHHHBB",22,0,seq,win,win,0,0,0,width,height,0,0,0)
                conn.sendall(resize+bytes(32-len(resize)))
            elif frames in (2,4) and not files:
                kind=2 if frames==2 else 3
                conn.sendall(packet("BBHIIIIhhhhHBB",kind,67,seq,900,0x115,win,0,40,40,40,40,0,1,0))
        else:
            raise RuntimeError(f"unrecognised X request {cmd}")
    print("BP-X11-PROTOCOL",present,flush=True)
    # egui measures the modal before its first visible frame.
    if not files:
        assert present[1][2]!=present[-1][2]

if __name__=="__main__":
    if not (sys.platform=="linux" and Path.cwd()==Path("/run/bp/work") and
            os.environ.get("BP_TEST_GUEST")=="isolated-arch" and not os.getenv("DISPLAY")):
        raise RuntimeError("Only inside the isolated BP test guest")
    path=Path("/tmp/.X11-unix/X87")
    path.parent.mkdir(exist_ok=True)
    env=dict(os.environ,DISPLAY=":87",XAUTHORITY="/dev/null")
    with socket.socket(socket.AF_UNIX,socket.SOCK_STREAM) as server:
        server.settimeout(35)
        server.bind(str(path))
        server.listen(1)
        annual=Path("/var/tmp/year/Haus-am-Hof.kionovbp")
        raft=os.getenv("BP_RAFT_VIEW")=="1"
        if raft:
            if os.getenv("BP_RETURN_VIEW") or os.getenv("BP_RETURN_EXPORTS"):
                raise RuntimeError("Conflicting window probes")
            annual=Path("/var/tmp/r-a11.kionovbp")
            if Path("/run/bp/m/raft-A.xlsm").is_file():
                annual=Path("/var/tmp/r-a11-saved.kionovbp")
            if not annual.is_file() or annual.is_symlink():
                raise RuntimeError("Missing annual F2 study")
            server.settimeout(180)
        extra=[str(annual),"--klimahaus","--it" if raft else "--de"] if annual.is_file() else []
        view=os.getenv("BP_RETURN_VIEW")
        screenshot = "linux-raft.png" if raft else "linux-window.png"
        args=["./kionov","--native-probe",screenshot,*extra]
        if view:
            kind, v = view.split("-")
            if not kind.isascii() or not kind.isalpha() or v not in ("A","B"):
                raise ValueError("Unexpected return view")
            files = [f"/run/bp/m/{kind}-{k}-{v}.{ext}" for k, ext in
                     (("source","xlsm"),("export","xlsx"),("returned","xlsm"))]
            command = "--kh-open-roundtrip"
            if os.getenv("BP_RETURN_PAIR") == "1":
                if os.getenv("BP_RETURN_EXPORTS"):
                    raise ValueError("Conflicting export and A/B probes")
                command = "--kh-open-roundtrip-pair"
                files = [f"/run/bp/m/{kind}-{letter}-{role}.{ext}"
                         for letter in "AB"
                         for role, ext in (("source", "xlsm"), ("export", "xlsx"), ("returned", "xlsm"))]
            elif os.getenv("BP_RETURN_EXPORTS") == "1":
                screenshot = "linux-exports.png"
                command = "--kh-open-exports"
                files = [files[1], f"/run/bp/m/{kind}-second-{v}.xlsx"]
            args=["./kionov",command,*files,"--native-probe",screenshot,
                  "--de" if v=="A" else "--it"]
        app=sp.Popen(args,env=env)
        try:
            channel,_=server.accept()
            with channel:
                channel.settimeout(540 if view else 240 if annual.is_file() else 35)
                exercise(channel, bool(view) or annual.is_file())
                assert app.wait(timeout=45)==0
            png=Path(screenshot).read_bytes()
            assert png[1:4]==b"PNG" and struct.unpack_from(">II",png,16)==(980,720)
            print("BP-X11-PNG",hashlib.sha256(png).hexdigest(),len(png),flush=True)
        finally:
            if app.poll() is None:
                app.terminate()
                app.wait(timeout=5)
            path.unlink()
