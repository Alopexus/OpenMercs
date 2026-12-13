"""Experimental API 2 executable extension laboratory for the offline SDK only."""
from pathlib import Path
import argparse

# Header OMP2, version 1. Instruction stream of unsigned bytes.
# Guest storage is one fixed 32-byte stack, no heap or host references.
# The only capability is to return RGB for a title preview at a supplied tick.
class Preview:
    def __init__(self, code, *, enabled=False, online=False):
        if online or not enabled:
            raise ValueError("Offline preview requires explicit activation")
        if type(code) is not bytes or not 6 <= len(code) <= 256 or code[:5] != b"OMP2\x01":
            raise ValueError("Expected OMP2 v1 with at most 256 bytes")
        self.code=code
        self.enabled=True

    def draw(self,tick):
        if not self.enabled:
            return None
        if type(tick) is not int or not 0 <= tick <= 255:
            raise ValueError("Only a one-byte clock is supplied")
        stack=bytearray(32)
        sp=0
        pc=5
        try:
            for _ in range(128):
                op=self.code[pc]
                pc+=1
                if op in (1,2):
                    stack[sp]=self.code[pc] if op==1 else tick
                    pc+=int(op==1)
                    sp+=1
                elif op in (3,4,5):
                    if sp<2:
                        raise ValueError("stack underflow")
                    a,b=stack[sp-2],stack[sp-1]
                    sp-=1
                    stack[sp-1]=((a+b)&255) if op==3 else (a^b if op==4 else a*b//255)
                elif op==6:
                    pc=self.code[pc]
                    if pc<5:
                        raise ValueError("jump outside instructions")
                elif op==0 and sp==3:
                    return tuple(stack[:3])
                else:
                    raise ValueError("invalid instruction or output")
            raise ValueError("instruction budget exhausted")
        except (IndexError,ValueError):
            self.enabled=False
            return None

def demo():
    # A cyan wordmark whose red channel changes with the preview time.
    code=b"OMP2\x01"+bytes([2,1,63,5,1,96,3,1,208,1,255,0])
    plugin=Preview(code,enabled=True)
    assert plugin.draw(0)==(96,208,255)
    assert plugin.draw(255)==(159,208,255)
    for fault in [bytes([6,5]),bytes([2])*33,b"\x03",b"\xff",b"\x01"]:
        broken=Preview(b"OMP2\x01"+fault,enabled=True)
        assert broken.draw(0) is None and not broken.enabled and broken.draw(1) is None
    for args in [{},{"enabled":True,"online":True}]:
        try:
            Preview(code,**args)
        except ValueError:
            continue
        raise AssertionError("permission bypass")
    return plugin

if __name__=="__main__":
    parser=argparse.ArgumentParser()
    parser.add_argument("--enable-offline-preview",action="store_true")
    parser.add_argument("--program",type=Path)
    args=parser.parse_args()
    if not args.enable_offline_preview:
        parser.error("Use --enable-offline-preview in an offline SDK session.")
    if args.program:
        with args.program.open("rb") as stream:
            plugin=Preview(stream.read(257),enabled=True)
    else:
        plugin=demo()
    for frame in range(0,256,17):
        rgb=plugin.draw(frame)
        if rgb is None:
            raise SystemExit("Preview disabled after fault")
        print(f"Frame {frame:3d}   #{bytes(rgb).hex()}   OPENMERCS")
