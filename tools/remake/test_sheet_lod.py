"""Focused topology and transition regressions; no archive or GPU required."""
import unittest
import numpy as np
from world_sheet_lod import simplify, fingerprint, model_cells, cell_pins, cell_borders, has_area

def grid(side=10):
    p=np.array([[x*100.,y*100.,0.] for y in range(side) for x in range(side)],dtype='<f4')
    uv=p[:,:2]/1600.
    t=[]
    for y in range(side-1):
        for x in range(side-1):
            a=y*side+x;t.extend(((a,a+1,a+side),(a+1,a+side+1,a+side)))
    return p,uv,np.array(t,dtype='<u4')

class SheetLodTests(unittest.TestCase):
    def test_planar_reduction_keeps_boundary_and_uv_orientation(self):
        p,uv,t=grid()
        reduced,m,r=simplify(p,uv,t,.55,.35)
        self.assertLess(len(reduced),len(t))
        edge=np.flatnonzero((p[:,0]==0)|(p[:,0]==900)|(p[:,1]==0)|(p[:,1]==900))
        np.testing.assert_array_equal(m[edge],edge)
        for a in np.linspace(0,1,101):
            q=p[t]*(1-a)+p[m[t]]*a
            signed=np.cross(q[:,1]-q[:,0],q[:,2]-q[:,0])[:,2]
            self.assertTrue(np.all(signed>=-1e-6))
        mapped=m[t];live=np.all(mapped!=np.roll(mapped,1,axis=1),axis=1)
        np.testing.assert_array_equal(mapped[live],reduced)
    def test_separate_uv_chart_edges_do_not_move(self):
        p,uv,t=grid(5)
        # Duplicate a complete chart at the same geometric points, different UV.
        n=len(p);p=np.concatenate((p,p));uv=np.concatenate((uv,uv+10));t=np.concatenate((t,t+n))
        reduced,m,r=simplify(p,uv,t,.2,10.)
        np.testing.assert_array_equal(m,np.arange(len(p)))
        np.testing.assert_array_equal(t,reduced)
    def test_cell_borders_hold_at_every_level(self):
        # L12: a ground plan (x, z) cut into the client's 8x8 cells; with the
        # cells' borders pinned, each cell's border is the same at each level.
        side=33
        p,uv,t=grid(side)
        p=p[:,[0,2,1]].copy()
        cells,bands=model_cells([(p,t)])
        pins=cell_pins(len(p),t,cells[0],bands[0])
        self.assertEqual(len(set(cells[0].tolist())),64)
        def levels(extra):
            out=[(t,cells[0])];tt,cc=t,cells[0]
            for ratio,tolerance in ((.55,.35),(.55,1.25)):
                reduced,m,r=simplify(p,uv,tt,ratio,tolerance,extra)
                mapped=m[tt];live=np.all(mapped!=np.roll(mapped,1,axis=1),axis=1)
                tt,cc=reduced,cc[live];out.append((tt,cc))
            return out
        pinned=levels(pins)
        self.assertLess(len(pinned[2][0]),len(t))
        borders=[cell_borders(p,a,b) for a,b in pinned]
        self.assertEqual(borders[1],borders[0]);self.assertEqual(borders[2],borders[0])
        # Control: without the cells' pins a coarser level moves a border.
        free=[cell_borders(p,a,b) for a,b in levels(None)]
        self.assertNotEqual(free[2],free[0])
    def test_cells_match_the_clients_rule(self):
        # Middles in f64, the grid over their extent, the last cell closed.
        p=np.array([[0,0,0],[300,0,0],[0,0,300],[800,0,800],[500,0,800],[800,0,500]],dtype='<f4')
        t=np.array([[0,1,2],[3,4,5]],dtype='<u4')
        cells,bands=model_cells([(p,t)])
        self.assertEqual(cells[0].tolist(),[0,63])
        self.assertFalse(bands[0].any())
    def test_a_collapsed_chart_the_source_carries_is_not_new(self):
        # L12b: L10's TL1LUTRA carries one sliver with a collapsed UV map.
        from audit_sheet_lod import new_collapsed
        p,uv,t=grid(4)
        p=p.astype(np.float64)*.01;uv=uv.astype(np.float64)
        uv[15]=uv[14]
        sliver=[i for i,tri in enumerate(t.tolist()) if sorted(tri)==[11,14,15]]
        self.assertEqual(len(sliver),1)
        # The full mesh carries it and the level keeps it: nothing new.
        self.assertEqual(new_collapsed(p,uv,t,t[::2] if sliver[0]%2==0 else t[1::2]),0)
        self.assertEqual(new_collapsed(p,uv,t,t),0)
        # Control: a level holding it where the full mesh does not.
        rest=np.delete(t,sliver,axis=0)
        self.assertEqual(new_collapsed(p,uv,rest,t),1)
    def test_fingerprint_sees_every_byte(self):
        self.assertEqual(fingerprint(b''),'cbf29ce484222325')
        self.assertNotEqual(fingerprint(b'abcd'),fingerprint(b'abce'))
        self.assertNotEqual(fingerprint(b'abcd'),fingerprint(b'abdc'))

    def test_a_triangle_with_no_area_is_not_read(self):
        # L11: the client's has_area: three corners in a line draw nothing.
        p=np.array([[-186.38434,15565.742,-59143.988],[-73.954612,15494.826,-58974.323],
                    [38.475114,15423.907,-58804.651],[0.,0.,0.],[100.,0.,0.]],dtype='<f4')
        p[1]=(p[0].astype(np.float64)+p[2].astype(np.float64))/2
        t=np.array([[0,1,2],[0,3,4],[3,4,1]],dtype='<u4')
        keep=has_area(p,t)
        self.assertEqual(keep.tolist()[1:],[True,True])
        c=p.astype(np.float64)[t[0].astype(np.int64)]
        self.assertEqual(bool(keep[0]),bool(np.any(np.cross(c[1]-c[0],c[2]-c[0])!=0.0)))
        line=np.array([[0.,0.,0.],[1.,1.,1.],[2.,2.,2.]],dtype='<f4')
        self.assertFalse(has_area(line,np.array([[0,1,2]],dtype='<u4'))[0])

if __name__=='__main__': unittest.main()