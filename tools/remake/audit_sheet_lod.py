"""Independent sidecar audit; run in headless Blender for surface distances."""
import argparse
import hashlib
import json
from pathlib import Path
import struct
import sys
import numpy as np
sys.path.insert(0,str(Path(__file__).resolve().parent))
from world_uv_unwrap import read_glb,array,metrics

def read(path):
    b=path.read_bytes(); assert b[:8]==b'OMLOD001'; at=8
    def word():
        nonlocal at
        v=struct.unpack_from('<I',b,at)[0]; at+=4; return v
    out=[]
    for _ in range(word()):
        block,nparts=word(),word()
        for pi in range(nparts):
            n,nlevels=word(),word(); levels=[]
            for _ in range(nlevels):
                count=word()
                t=np.frombuffer(b,dtype='<u4',count=count*3,offset=at).reshape(-1,3);at+=count*12
                m=np.frombuffer(b,dtype='<u4',count=n,offset=at);at+=n*4
                levels.append((t,m))
            out.append((block,pi,levels))
    assert at==len(b)
    return out

def collapsed_keys(p,uv,t):
    """The triangles of t (by sorted corners) whose UV map metrics() calls collapsed."""
    return {tuple(sorted(map(int,tri))) for tri in t[metrics(p[t],uv[t])[2]]}

def new_collapsed(p,uv,full,target):
    """L12b: the target's collapsed-UV triangles that are not the full mesh's own.

    A source model may carry a sliver whose UV map is already collapsed (L10's
    TL1LUTRA, one); a level that keeps it untouched has made nothing worse.
    """
    return len(collapsed_keys(p,uv,target)-collapsed_keys(p,uv,full))

def audit(package):
    d,b=read_glb(package/'model.glb'); reports=[]
    nodes={x['extras']['block_index']:x for x in d['nodes'] if 'mesh' in x}
    for block,pi,levels in read(package/'sheet-lod.bin'):
        prim=d['meshes'][nodes[block]['mesh']]['primitives'][pi]
        p=array(d,b,prim['attributes']['POSITION']).astype(np.float64)*.01
        uv=array(d,b,prim['attributes']['TEXCOORD_0']).astype(np.float64)
        original=array(d,b,prim['indices']).reshape(-1,3)
        # L11: the full level is the triangles the client reads, those with
        # area (world_sheet_lod.has_area over the f32 corners).
        raw=array(d,b,prim['attributes']['POSITION']).astype(np.float64)[original.astype(np.int64)]
        original=original[np.any(np.cross(raw[:,1]-raw[:,0],raw[:,2]-raw[:,0])!=0.0,axis=1)]
        assert np.array_equal(original,levels[0][0])
        for li,(t,m) in enumerate(levels[:-1]):
            target=m[t]
            live=np.all(target!=np.roll(target,1,axis=1),axis=1)
            assert np.array_equal(target[live],levels[li+1][0])
            base=np.cross(p[t[:,1]]-p[t[:,0]],p[t[:,2]]-p[t[:,0]])
            bad=[]
            uvbad=[]
            for a in (.25,.5,.75,.999,1.):
                q=p[t]*(1-a)+p[target]*a
                cross=np.cross(q[:,1]-q[:,0],q[:,2]-q[:,0])
                bad.append(int(np.sum(np.sum(cross*base,axis=1)<-1e-12)))
                u=uv[t]*(1-a)+uv[target]*a
                x,y=u[:,1]-u[:,0],u[:,2]-u[:,0]
                ox,oy=uv[t[:,1]]-uv[t[:,0]],uv[t[:,2]]-uv[t[:,0]]
                uvbad.append(int(np.sum((x[:,0]*y[:,1]-x[:,1]*y[:,0])*(ox[:,0]*oy[:,1]-ox[:,1]*oy[:,0]) < -1e-14)))
            boundary={}
            for tri in t:
                for x,y in zip(tri,np.roll(tri,-1)):
                    key=tuple(sorted((int(x),int(y))));boundary[key]=boundary.get(key,0)+1
            pin={v for edge,count in boundary.items() if count!=2 for v in edge}
            assert all(m[v]==v for v in pin)
            r={'block':block,'primitive':pi,'level':li,'triangles':len(t),'next_triangles':int(live.sum()),'boundary_vertices':len(pin),'morph_flip_counts':bad,'uv_flip_counts':uvbad,'source_uv':metrics(p[t],uv[t])[0],'target_uv':metrics(p[target[live]],uv[target[live]])[0],'target_uv_new_collapsed':new_collapsed(p,uv,original,target[live])}
            try:
                from mathutils.bvhtree import BVHTree
                from mathutils import Vector
                fine=BVHTree.FromPolygons(p.tolist(),t.tolist(),all_triangles=True)
                coarse=BVHTree.FromPolygons(p.tolist(),target[live].tolist(),all_triangles=True)
                # All fine vertices plus triangle centres; all coarse centres.
                points=np.concatenate((p[np.unique(t)],p[t].mean(axis=1)))
                ds=[coarse.find_nearest(Vector(q))[3] for q in points]
                reverse=[fine.find_nearest(Vector(q))[3] for q in p[target[live]].mean(axis=1)]
                r['surface_samples']=[len(ds),len(reverse)]
                r['sampled_surface_error_metres']=[float(max(ds)),float(max(reverse))]
            except ImportError: pass
            reports.append(r)
    print(json.dumps(reports,indent=2),flush=True)
    return reports
if __name__=='__main__':
    args=sys.argv[sys.argv.index('--')+1:] if '--' in sys.argv else sys.argv[1:]
    report=audit(Path(args[0]))
    if len(args)>1: Path(args[1]).write_text(json.dumps(report,indent=2)+'\n',encoding='utf-8')