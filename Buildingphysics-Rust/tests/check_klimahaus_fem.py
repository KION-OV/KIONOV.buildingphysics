"""Audit the FEM tables, geometry, two film definitions and numerical results.

Only the optional --pdf check uses PyMuPDF. The numerical checker is also
executed on the isolated Linux machine.
"""
import argparse
import csv
import json
import math
from pathlib import Path


def read(path):
    return json.loads(path.read_bytes())


def close(a,b,tol=1e-8):
    assert math.isclose(a,b,abs_tol=tol,rel_tol=tol),(a,b)


def benchmark(check):
    assert check["passed"]
    assert len(check["column"])==28 and len(check["wall"])==9
    for series, name in (("column","max_column_k"),("wall","max_wall_k")):
        values=check[series]
        assert len({tuple(q["point_m"]) for q in values})==len(values)
        error=max(abs(q["reference_c"]-q["c"]) for q in values)
        close(check[name],error)
        assert error<=0.1
    assert check["max_fourier_k"]<0.01 and check["wall_reference_w_m"]==9.5
    flow=check["wall_mesh"]["fine"]["flux"]
    close(check["max_flow_delta_w_m"],max(abs(flow[k]-9.5) for k in ("in_w_m","out_w_m")))
    assert check["max_flow_delta_w_m"]<=0.1
    print("BP-FEM-REF",check["max_column_k"],check["max_wall_k"],flow["in_w_m"])


def point_on(a, b, point):
    """The projected roof edge need not be horizontal or vertical."""
    length=math.dist(a,b)
    if not length>1e-10:
        return False
    dx,dy=b[0]-a[0],b[1]-a[1]
    u,v=point[0]-a[0],point[1]-a[1]
    return (abs(u*dy-v*dx)<=1e-8*length
            and -1e-8<=(u*dx+v*dy)/length<=length+1e-8)


def check_solve(q, model, physical=None):
    if physical is not None:
        assert len(physical)==len(model["edges"])
    dt=model["inside_c"]-model["outside_c"]
    low,high=q["coarse"],q["fine"]
    for mesh in (low,high):
        assert mesh["residual"]<1e-8 and mesh["iterations"]>0
        assert mesh["elements"]>0 and mesh["nodes"]>0
        t=mesh["surface"]
        close((t["c"]-model["outside_c"])/dt,t["factor"])
        assert 0<t["factor"]<1
        assert any(e["side"]=="inside" and
                   point_on(*(physical[i] if physical is not None else (e["a"],e["b"])),t["at"])
                   for i,e in enumerate(model["edges"]))
        f=mesh["flux"]
        avg=(f["in_w_m"]+f["out_w_m"])/2
        close(avg/dt,f["l2d_w_mk"])
        close(abs(f["out_w_m"]-f["in_w_m"])/avg,f["imbalance"])
    close(q["flow_delta"],abs(low["flux"]["l2d_w_mk"]/high["flux"]["l2d_w_mk"]-1))
    close(q["factor_delta"],abs(low["surface"]["factor"]-high["surface"]["factor"]))
    close(q["surface_delta_k"],abs(low["surface"]["c"]-high["surface"]["c"]))
    assert high["elements"]==4*low["elements"]
    assert q["converged"]==(q["flow_delta"]<=0.01 and q["factor_delta"]<=0.005
        and q["surface_delta_k"]<=0.1 and max(low["flux"]["imbalance"],high["flux"]["imbalance"])<=0.0001)


def model_values(item, coldest):
    m=item["model"]
    t,h=m["surface"],m["loss"]
    v=item["results"]
    assert v["preview_only"] and len(v["model_sha256"])==64
    assert t["inside_c"]==h["inside_c"]==20
    close(t["outside_c"],coldest)
    assert h["outside_c"]==t["outside_c"] and t["regions"]==h["regions"]
    assert len(t["edges"])==len(h["edges"])
    for a,b in zip(t["edges"],h["edges"],strict=True):
        assert (a["a"],a["b"],a["side"])==(b["a"],b["b"],b["side"])
        if a["side"]=="inside":
            frame=m.get("mount") and a["r"]==0.13
            assert (frame or a["r"] in (0.25,1.0)) and b["r"] in (0.10,0.13,0.17)
        elif a["side"]=="soil":
            assert m.get("soil") and a["r"]==0.04 and b["r"]==0
        elif a["side"]=="outside":
            assert a["r"]==0.04 and b["r"]==0.04
        else:
            assert a["side"]=="adiabatic" and a["r"]==b["r"]==0
    layers={p["code"]:p for p in m["layers"]}
    for p in layers.values():
        assert p["width_m"]>0 and p["lambda"]>0
        b=p["branch"]
        if b:
            close(p["lambda"],(1-b["fraction"])*b["base_lambda"]+b["fraction"]*b["lambda"])
    for cell in t["regions"]:
        close(layers[cell["id"]]["lambda"],cell["lambda"])
    assert v["homogenised"]==any(q["branch"] for q in layers.values())
    reference=0
    for ref in m["references"]:
        family=[a for key,a in layers.items() if key.startswith(ref["arm"])]
        assert family and (ref["length_m"]>=1 or (m.get("mount") and ref["arm"]=="F"))
        u=1/(ref["rsi"]+ref["rse"]+sum(a["width_m"]/a["lambda"] for a in family))
        if m.get("soil") and ref["arm"]=="B":
            u=m["soil"]["hg_w_k"]/m["soil"]["area_m2"]
        close(u,ref["u_w_m2k"])
        reference+=u*ref["length_m"]
    close(v["reference_w_mk"],reference)
    roof=m.get("roof")
    assert (roof is not None)==(m["form"]=="pitched_roof")
    physical=roof["edges"] if roof else None
    check_solve(v["temperature"],t,physical)
    check_solve(v["heat"],h,physical)
    assert v["converged"]==(v["temperature"]["converged"] and v["heat"]["converged"])
    close(v["heat"]["fine"]["flux"]["l2d_w_mk"]-reference,v["psi_external_w_mk"])


def installed(m, x, expected):
    mount=m["mount"]
    t=m["surface"]
    v=x["installation"]
    assert m["form"] in ("head","sill","jamb","threshold")
    assert mount["visible_m"]>0 and mount["depth_m"]>0 and mount["gap_m"]>0
    surf=1 if m["form"] in ("sill","threshold") else -1
    inside=mount["x_m"]+mount["depth_m"]
    for p,y in ((v["wall"],0.), (v["frame"],surf*mount["gap_m"])):
        close(p["at"][0],inside)
        close(p["at"][1],y)
        close(p["factor"],(p["c"]-t["outside_c"])/(20-t["outside_c"]))
        assert x["temperature"]["fine"]["surface"]["c"]<=p["c"]+1e-8
    close(v["frame_1d_c"],20-0.13*mount["uf"]*(20-t["outside_c"]))
    regs={q["id"]:q for q in t["regions"]}
    assert {"J","L","F"}<=set(regs)
    f=regs["F"]
    close(f["b"][0]-f["a"][0],mount["depth_m"])
    close(f["b"][1]-f["a"][1],mount["visible_m"]+mount["cover_m"])
    close(f["lambda"],mount["depth_m"]/(1/mount["uf"]-0.13-0.04))
    if m["form"]=="threshold":
        b,floor=m["references"]
        assert floor["arm"]=="B" and b["arm"]=="F"
    else:
        a,b=m["references"]
        assert a["arm"]=="A" and b["arm"]=="F"
        close(a["length_m"],max(1.,3*max(r["b"][0] for k,r in regs.items() if k.startswith("A")))
              +mount["cover_m"]+mount["gap_m"])
    close(b["length_m"],mount["visible_m"])
    close(b["u_w_m2k"],mount["uf"])
    if expected is not None:
        assert len(expected)==14
        for line,value in zip(expected,[0.13,mount["uf"],v["frame_1d_c"],v["wall"]["c"],v["frame"]["c"],
                     mount["x_m"]*1000,mount["depth_m"]*1000,mount["visible_m"]*1000,
                     mount["gap_m"]*1000,mount["cover_m"]*1000,mount["gap_lambda"],mount["lining_lambda"],
                     int(mount["assumed"]),int(mount["from_plan"])],strict=True):
            close(float(line.replace(",",".")),value)


def dxf_points(filename):
    s=filename.read_text(encoding="utf-8").splitlines()
    assert len(s)%2==0
    pts={}
    kind=None
    for code,value in zip(s[::2],s[1::2]):
        if int(code)==0:
            kind=value
            layer=x=None
        elif kind=="VERTEX":
            if int(code)==8:
                layer=value
            elif int(code)==10:
                x=float(value)
            elif int(code)==20:
                assert layer and x is not None
                pts.setdefault(layer,[]).append((x,float(value)))
    return pts


def audit_corners(data, root, sliced=False):
    """Compare every material polygon with the FEM mesh, including the mitre.

    Drawing cuts are closer to the connection than the numerical cuts.
    Integrate each material across the mesh, removing only the rectangular
    extension of its own arm. The corner itself must match exactly.
    """
    folder=root/"Anschluesse"
    details=read(folder/"Anschluesse.json")
    plans={d["code"]:d for d in details["details"]}
    positions={v["id"]:v for v in details["lines"]}
    done=set()
    pairs=set()
    affected=set()

    def almost(a,b):
        return all(abs(u-v)<1e-6 for u,v in zip(a,b,strict=True))

    def area(poly):
        return abs(sum(a[0]*b[1]-b[0]*a[1] for a,b in zip(poly,poly[1:]+poly[:1])))/2

    def spans(a,b,seg):
        # The editor requires lengths >= 1 mm. A shorter collinear end
        # can share a longer stroke but must retain its layer identifier.
        x,y,u,v=seg
        start=complex(x,y)
        d=complex(u,v)-start
        assert abs(d)>=1e-3-1e-8
        p,q=((complex(*pt)-start)/d for pt in (a,b))
        return max(abs(p.imag),abs(q.imag))<1e-8 and min(p.real,q.real)>-1e-8 and max(p.real,q.real)<1+1e-8

    for section in data["sections"]:
        m=section["model"]
        if bool(m.get("span")) != sliced:
            continue
        if m["form"] not in ("corner","reentrant","divided_corner") or not m.get("interfaces"):
            assert not sliced
            continue
        layers={u["code"]:u for u in m["layers"]}
        w,d=(sum(u["width_m"] for k,u in layers.items() if k.startswith(arm)) for arm in "AB")
        assert w>0 and d>0 and m["interfaces"][0][0]==[0,0]
        close(m["interfaces"][0][1][0],w)
        close(m["interfaces"][0][1][1],d)
        inside=m["form"]!="corner"
        length={u["arm"]:u["length_m"] for u in m["references"]}
        assert set(length)=={"A","B"}
        close(length["A"],max(1.,3*w)+(0 if inside else d))
        close(length["B"],max(1.,3*d)+(0 if inside else w))
        size=dict.fromkeys(layers,0.)
        portion=0.
        for r in m["surface"]["regions"]:
            (x,y),(xx,yy)=r["a"],r["b"]
            slab=(xx-x)*(yy-y)
            assert slab>0
            if r.get("below"):
                other=r["below"]
                close(layers[other["id"]]["lambda"],other["lambda"])
                assert other["id"].startswith("B") and r["id"].startswith("A")
                close(y*w,x*d)
                close(yy*w,xx*d)
                portion+=xx-x
                slab/=2
                size[other["id"]]+=slab
            size[r["id"]]+=slab
        close(portion,w)
        if m["form"]=="divided_corner":
            if sliced:
                assert m["span"]["with_partition"]
            else:
                assert len(section["positions"])%2==0
            for ix in section["positions"]:
                row=data["positions"][ix]
                if sliced:
                    pairs.add((m["span"]["peer"],row["id"]))
                    continue
                u=positions[row["id"]]["line"]
                paired=tuple(sorted(data["positions"][j]["id"] for j in section["positions"]
                    if positions[data["positions"][j]["id"]]["line"]["a"]==u["a"]
                    and positions[data["positions"][j]["id"]]["line"]["b"]==u["b"]))
                assert len(paired)==2 and {positions[j]["line"]["kind"] for j in paired}=={"reentrant","partition"}
                pairs.add(paired)
            length["C"]=-min(r["a"][1] for r in m["surface"]["regions"])
            close(length["C"],max(1.,3*sum(v["width_m"] for k,v in layers.items() if k.startswith("C"))))
        for ix in section["positions"]:
            row=data["positions"][ix]
            now=positions[row["id"]]
            code=now["detail"]
            affected.add(ix)
            assert row["detail"]==code and row["place"]==now["location_hash"] and row["token"]==now["type_hash"]
            if code in done:
                continue
            done.add(code)
            cad=read(folder/"KIONOV.plan"/(code+".json"))["items"]
            segments={e["id"]:(e["a"]["x"],-e["a"]["y"],e["b"]["x"],-e["b"]["y"]) for e in cad if e["kind"]=="line"}
            links=read(folder/(code+"-IDs.json"))
            dxf=dxf_points(folder/(code+".dxf"))
            shapes={h["label"]:h for h in plans[code]["shapes"] if h["closed"]}
            assert set(shapes)==set(layers)
            for k,sub in shapes.items():
                points=[(v["x"],v["y"]) for v in sub["points"]]
                assert len(points)==4
                for a,b in zip(points,points[1:]+points[:1]):
                    assert any(almost(a,b1) for b1 in dxf[sub["layer"]])
                    assert any(spans(a,b,segments[link["item"]]) for link in links if link["label"]==k and
                               link["layer"]==sub["layer"] and link["item"] in segments),(code,k,a,b)
                arm=k[0]
                if arm=="C":
                    reach=-min(x for x,y in points)-d
                else:
                    reach=max((x if arm=="A" else (-y if inside else y)) for x,y in points)
                assert 0<reach<length[arm]
                close(size[k],area(points)+(length[arm]-reach)*layers[k]["width_m"])
    if sliced:
        assert len(affected)==sum(len(q["positions"]) for q in data["sections"] if q["model"].get("span"))
        print("BP-FEM-HEIGHT",root.name,len(done),len(affected),len(pairs))
        return
    assert pairs=={("J-0011","J-0014"),("J-0012","J-0020")},pairs
    assert len(affected)==12,affected
    print("BP-FEM-CORNER",root.name,len(done),len(affected),len(pairs))


def audit_openings(data, root, use_pdf, nature_details=False):
    folder=root/"Anschluesse"
    details=read(folder/"Anschluesse.json")
    plans={d["code"]:d for d in details["details"]}
    positions={v["id"]:v for v in details["lines"]}
    done=set()
    pages={}
    if use_pdf:
        import fitz
        with fitz.open(root/"Anschluesse.pdf") as pdf:
            for page in pdf:
                lines=page.get_text().splitlines()
                for line in lines[4:8]:
                    if line.startswith(("KH-11-","KH-12-")) and len(line)>11:
                        pages[line.split()[0]]=" ".join(lines)
    def point(p):
        return p["x"],p["y"]
    def almost(a,b):
        return all(abs(u-v)<1e-6 for u,v in zip(a,b,strict=True))
    # audit_soil checks the installed threshold and its cut separately.
    mounted=[s for s in data["sections"] if s["model"].get("mount")
             and not (nature_details and s["model"].get("soil"))]
    for section in mounted:
        m=section["model"]
        q=m["mount"]
        assert q["assumed"] and not q["from_plan"]
        for ix in section["positions"]:
            row=data["positions"][ix]
            now=positions[row["id"]]
            code=now["detail"]
            assert row["detail"]==code and row["place"]==now["location_hash"] and row["token"]==now["type_hash"]
            door=now["line"]["kind"].startswith("door")
            assert (q["ug"] is None)==(q["edge_psi"] is None)==door
            assert (q["ud"] is not None)==door
            if door:
                assert q["ud"]!=q["uf"]
            if now["line"]["kind"]=="jamb":
                override=now["line"]["parts"][1]=="F-20" and not (nature_details and root.name=="V02")
                assert override==math.isclose(q["x_m"],0.134)
            if code in done:
                continue
            done.add(code)
            item=plans[code]
            cad=read(folder/"KIONOV.plan"/(code+".json"))["items"]
            segments=[(*point(e["a"]),*point(e["b"])) for e in cad if e["kind"]=="line"]
            dxf=dxf_points(folder/(code+".dxf"))
            for k,layer in (("F","KH-FRAME"),("J","KH-JOINT"),("L","KH-INSULATION")):
                sub,=(n for n in item["shapes"] if n["layer"]==layer and n["label"]==("U" if k=="L" else k))
                pts=[point(i) for i in sub["points"]]
                assert len(pts)==4 and sub["closed"]
                rect,=(r for r in m["loss"]["regions"] if r["id"]==k)
                (left,bottom),(right,top)=rect["a"],rect["b"]
                for pt in ((left,bottom),(right,bottom),(right,top),(left,top)):
                    assert any(almost(pt,b) for b in pts) and any(almost(pt,b) for b in dxf[layer])
                for a,b in zip(pts,pts[1:]+pts[:1]):
                    # The common edge of adjacent polygons is drawn once.
                    assert any(almost((a[0],-a[1],b[0],-b[1]),s)
                               or almost((b[0],-b[1],a[0],-a[1]),s) for s in segments)
            if use_pdf:
                p=pages[code]
                for n in (q["visible_m"],q["gap_m"],q["cover_m"]):
                    assert f"{1000*n:.1f}".replace(".",",")+" mm" in p
                assert f'{q["uf"]:.3f}'.replace(".",",") in p
    assert len(done)==len(mounted)>0
    assert data["coverage"]["converged"]==(120 if nature_details else 107)
    assert sum(len(s["positions"]) for s in mounted)==63
    assert all(p.get("reason") for p in data["positions"] if not p.get("section"))
    print("BP-FEM-OPEN",root.name,len(done),63)


def audit_soil(data, base, plan, statik, test_case):
    """Repeat the monthly correction, lengths, areas and boundary checks.
    Compare the geometry with each exported local construction detail.
    """
    cuts=[e for e in data["sections"] if e["model"].get("soil")]
    trace=base/"FEM"/"FEM-Erdreich.csv"
    if not cuts:
        assert not test_case and not trace.exists()
        return
    report=statik["review"]
    month=report["joints"]["soil"]
    months=month.get("monthly_c")
    if months is not None:
        assert len(months)==12
        close(sum(months)/12,month["annual_c"])
        close(min(months),month["outside_c"])
        ix=month["month"]-1
        close(months[ix],min(months))
        close(months[ix-1],month["previous_c"])
    close(month["ground_c"],(month["annual_c"]+month["previous_c"])/2)
    close(20-month["fi"]*(20-month["outside_c"]),month["ground_c"])
    with trace.open("r",encoding="utf-8-sig",newline="") as stream:
        head,*raw=csv.reader(stream,delimiter=";")
    assert len(head) in (30,34,40) and all(len(e)==len(head) for e in raw)
    if len(head)>=34:
        assert head[30:34]==["P x0 m","P y0 m","P x1 m","P y1 m"]
    if len(head)==40:
        assert head[34:]==["T B","T x0 m","T y0 m","T x1 m","T y1 m","T λ W/(mK)"]
    table={e[0]:e for e in raw}
    assert len(table)==len(raw)==sum(len(e["positions"]) for e in cuts)
    path=plan/"Anschluesse"
    details=read(path/"Anschluesse.json")
    plans={d["code"]:d for d in details["details"]}
    positions={v["id"]:v for v in details["lines"]}
    done=set()
    for entry in cuts:
        m=entry["model"]
        q=entry["results"]
        soil=m["soil"]
        spec=soil["joint"]
        level=-spec["spec"]["drop_mm"]/1000
        assert spec["foundation"]=="raft" and spec["lambda"]>0 and soil["climate"]==month
        assert m["form"] in ("threshold","raft")
        reading,=(f for f in report["ground"] if f["link"]["detail"]==spec["spec"]["row"])
        assert reading["matched"] and reading["speed"]==0 and reading["depth"]>=level-soil["bottom_m"]
        area,perimeter,hg=(reading[k] for k in ("area","perimeter","hg"))
        width=2*area/perimeter
        close(soil["characteristic_m"],width)
        close(soil["area_m2"],area)
        close(soil["perimeter_m"],perimeter)
        close(soil["hg_w_k"],hg)
        close(soil["left_m"],-2.5*width)
        close(soil["right_m"],0.5*width)
        close(soil["bottom_m"],-soil["slab_m"]-2.5*width)
        floor,=(v for v in m["references"] if v["arm"]=="B")
        close(floor["length_m"],width/2)
        close(floor["u_w_m2k"],hg/area)
        close(floor["length_m"]*floor["u_w_m2k"],hg/perimeter)
        if m["form"]=="raft":
            wall,=(v for v in m["references"] if v["arm"]=="A")
            close(wall["length_m"],max(1.,3*soil["wall_m"])-level)
        for key in ("surface","loss"):
            section=m[key]
            edge,=(v for v in section["edges"] if v["side"]=="soil")
            assert edge["a"]==[soil["left_m"],soil["bottom_m"]]
            assert edge["b"]==[soil["right_m"],soil["bottom_m"]]
            assert any(q["side"]=="outside" and q["a"]==[soil["left_m"],level] and q["b"]==[0,level] for q in section["edges"])
            if key=="surface":
                close(section["soil_c"],month["ground_c"])
                assert edge["r"]==0.04 and math.isfinite(q["temperature"]["fine"]["flux"]["soil_w_m"])
            else:
                assert "soil_c" not in section and edge["r"]==0 and "soil_w_m" not in q["heat"]["fine"]["flux"]
        regs=m["loss"]["regions"]
        size=lambda v:(v["b"][0]-v["a"][0])*(v["b"][1]-v["a"][1])
        ground=sum(size(v) for v in regs if v["id"] in {"P","S"})
        rim=spec["rim"]
        flush=spec["spec"].get("continuous",False)
        if flush:
            assert rim and len(head)>=34
            assert rim["width_m"]<soil["wall_m"] and rim["depth_m"]-level>=soil["slab_m"]-1e-9
            if m.get("mount"):
                assert m["mount"]["x_m"]>=rim["width_m"]-1e-9
        start=rim["width_m"] if flush else 0
        # The inboard strip replaces precisely this much of the slab. The
        # section outside the building and the analytical references stay put.
        close(ground,-soil["left_m"]*(level-soil["bottom_m"])+soil["right_m"]*2.5*width+soil["slab_m"]*start)
        slab=[v for v in regs if v["id"].startswith("B")]
        # A local bearing replaces finishes only above the chosen layer.
        # Derive its height from the original layer list, independently of
        # the solved coordinates and the companion drawing.
        door=m["form"]=="threshold"
        assert ("wall_support" if door else "door_support") not in spec["spec"]
        pick=spec["spec"].get("door_support" if door else "wall_support")
        extra=0.
        finish=start
        if pick:
            assert spec["support_build"]==pick["build"] and len(head)==40
            support_index=pick["layer"]
            assert 0<support_index<len(slab)
            height=sum(a["width_m"] for a in m["layers"] if a["code"].startswith("B") and int(a["code"][1:])>support_index)
            finish=(m["mount"]["x_m"]+m["mount"]["depth_m"]) if door else soil["wall_m"]
            assert finish>start and height>=0.001
            expected_seat=[start,-height,finish,0.,pick["lambda"]]
            region,=(v for v in regs if v["id"]=="T")
            for got,want in zip(region["a"]+region["b"]+[region["lambda"]],expected_seat,strict=True):
                close(got,want)
            extra=(finish-start)*height
            close(size(region),extra)
            assert any(q["code"]=="T" and abs(q["width_m"]-height)<1e-8 for q in m["layers"])
        else:
            assert "support_build" not in spec and not any(v["id"]=="T" for v in regs)
        close(sum(size(v) for v in slab)+extra,soil["slab_m"]*(width/2-start))
        for band in slab:
            close(band["a"][0],finish if pick and int(band["id"][1:])>support_index else start)
            close(band["b"][0],soil["right_m"])
        for j,r in enumerate(regs):
            for other in regs[j+1:]:
                assert any(min(r["b"][d],other["b"][d])-max(r["a"][d],other["a"][d])<1e-8 for d in (0,1))
        corners=[]
        if rim:
            edge,=(r for r in regs if r["id"]=="P")
            close(edge["lambda"],rim["width_m"]/rim["resistance"])
            base_y=level-rim["depth_m"]
            corners=[0 if flush else -rim["width_m"],base_y,start,0 if flush else level]
            for got,want in zip(edge["a"]+edge["b"],corners,strict=True):
                close(got,want)
            close(size(edge),rim["width_m"]*(rim["depth_m"]-(level if flush else 0)))
        else:
            assert not any(v["id"]=="P" for v in regs)
        for ix in entry["positions"]:
            row=data["positions"][ix]
            now=positions[row["id"]]
            code=now["detail"]
            raw=table[row["id"]]
            assert raw[:3]==[row["id"],code,entry["id"]] and raw[29]==q["model_sha256"]
            if len(head)>=34:
                if corners:
                    for got,want in zip(raw[30:34],corners,strict=True):
                        close(float(got.replace(",",".")),want)
                else:
                    assert not any(raw[30:34])
            if pick:
                assert raw[34]==str(pick["layer"])
                for got,want in zip(raw[35:],expected_seat,strict=True):
                    close(float(got.replace(",",".")),want)
            else:
                assert not any(raw[34:])
            assumed=spec["spec"]["assumed"] or bool(pick and pick["assumed"])
            assert raw[27:29]==[str(int(assumed)),str(int(q["converged"]))]
            for col in (3,4,5,6,7,8,9,10,11,12,13,14,15,16,20,21,22,23,24,25,26):
                val={3:spec["spec"]["row"],4:area,5:perimeter,6:width,7:hg,8:hg/area,9:month["month"],
                    10:month["outside_c"],11:month["previous_c"],12:month["annual_c"],13:month["ground_c"],
                    14:month["fi"],15:level,16:spec["lambda"],20:soil["left_m"],21:soil["right_m"],22:soil["bottom_m"],
                    23:q["temperature"]["fine"]["flux"]["soil_w_m"],24:q["temperature"]["fine"]["surface"]["c"],
                    25:q["heat"]["fine"]["flux"]["l2d_w_mk"],26:q["psi_external_w_mk"]}[col]
                close(float(raw[col].replace(",",".")),val)
            if rim:
                for k,v in enumerate(("resistance","width_m","depth_m")):
                    close(float(raw[k+17].replace(",",".")),rim[v])
            else:
                assert not any(raw[17:20])
            if code in done:
                continue
            done.add(code)
            item=plans[code]
            assert spec["assembly"] in item["parts"]
            shapes={v["label"]:v for v in item["shapes"] if v["closed"]}
            assert "S" in shapes and bool(rim)==("P" in shapes)
            assert bool(pick)==("T" in shapes)
            if pick:
                band,=(a for a in item["layers"] if a["id"]=="T")
                close(band["mm"],height*1000)
                close(band["conductivity"],pick["lambda"])
            assert all(k in shapes for k in ("B1","B2"))
            assert ("A1" in shapes)==(m["form"]=="raft")
            contour=[(v["x"],v["y"]) for v in shapes["S"]["points"]]
            close(max(p[1] for p in contour),level)
            left,right=min(p[0] for p in contour),max(p[0] for p in contour)
            low=min(p[1] for p in contour)
            occupied=0
            if rim:
                occupied=rim["width_m"]*((-soil["slab_m"]-base_y) if flush else rim["depth_m"])
            soil_area=abs(sum(x*y2-y*x2 for (x,y),(x2,y2) in zip(contour,contour[1:]+contour[:1])))/2
            close(soil_area,-left*(level-low)+right*(-soil["slab_m"]-low)-occupied)
            cad=read(path/"KIONOV.plan"/(code+".json"))["items"]
            dxf=dxf_points(path/(code+".dxf"))
            for k,sub in shapes.items():
                points=[(v["x"],v["y"]) for v in sub["points"]]
                if k!="S":
                    label="L" if k=="U" else k
                    cell,=(v for v in regs if v["id"]==label)
                    for i in (0,1):
                        close(min(p[i] for p in points),cell["a"][i])
                        if k.startswith("B") and i==0 or k.startswith("A") and i==1:
                            assert max(p[i] for p in points)<cell["b"][i]
                        else:
                            close(max(p[i] for p in points),cell["b"][i])
                for a in points:
                    assert any(math.dist(a,p)<1e-6 for p in dxf[sub["layer"]])
                    assert any(math.dist(a,(line[side]["x"],-line[side]["y"]))<1e-6
                               for line in cad if line["kind"]=="line" for side in ("a","b"))
    if test_case:
        assert len(cuts)==4 and len(done)==4
        assert {k for k in table}=={"J-0120"}|{f"J-{i:04d}" for i in range(45,57)}
        assert data["coverage"]["converged"]==120 and data["coverage"]["skipped"]==0
        assert all(p["below_minimum"] for p in data["positions"] if p["id"] in table)
        assert month["month"]==1
        assert statik["elevation"] == {"reference_m": 262, "offset_m": 0, "building_m": 262}
        close(month["ground_c"],6.2508333333333335,1e-8)
        close(width,4.600849421,1e-8)
    print("BP-FEM-SOIL",base.name,len(table),len(cuts),month["ground_c"])


def audit_nature_details(data, j, b, base):
    """Haus am Hof with F2, assumed installation and no FEM deductions."""
    from check_klimahaus_design_details import check_rows
    inputs=read(base/"Eingabeplan.json")["Eingaben"]
    outdoor,earth=check_rows(int(b),j["rows"],inputs,True)
    close(j["balance"]["exterior_w_k"],outdoor)
    close(j["balance"]["ground_w_k"],earth)
    coverage=data["coverage"]
    count=0 if b else 58
    assert coverage["sections"]==(46 if b else 42)
    assert coverage["converged"]==coverage["positions"]==120 and not coverage["skipped"]
    assert coverage["compared"]==coverage["a11_compared"]==120
    assert coverage["below_minimum"]==coverage["below_a11"]==count
    for key,n in {"assumed":0,"assigned":120,"missing":0,"omitted":0,"modeled":0,"fallback":120}.items():
        assert j["balance"][key]==n
    soil=set()
    doors=set()
    for cut in data["sections"]:
        model=cut["model"]
        ids={data["positions"][i]["id"] for i in cut["positions"]}
        if model.get("soil"):
            soil.update(ids)
            spec=model["soil"]["joint"]["spec"]
            assert spec["assumed"] and spec["row"]==14
            assert spec.get("continuous",False)==b
            door=model["form"]=="threshold"
            seat=spec.get("door_support" if door else "wall_support")
            assert (seat is not None)==b
            if seat:
                assert seat["assumed"] and seat["layer"]==3
                close(seat["lambda"],0.08 if door else 0.15)
        q=model.get("mount")
        if q and q["ud"] is not None:
            doors.update(ids)
            assert q["assumed"] and not q["from_plan"]
            close(q["uf"],1.0 if b else 1.41)
            close(q["ud"],1.30)
        elif q and b:
            close(q["depth_m"],0.080)
            close(q["x_m"],0.094)
            close(q["cover_m"],0.032)
            close(q["gap_m"],0.012)
            close(q["lining_lambda"],0.033)
    floor={f"J-{i:04d}" for i in range(45,57)}
    assert soil==floor|{"J-0120"} and len(doors)==4 and "J-0120" in doors
    for row in data["positions"]:
        assert row["declared"] is None
        assert row["psi_in_balance"]==1.0


def audit(root, use_pdf, strict, openings, raft, nature_details=False):
    benchmark(read(root/"FEM-Pruefung.json"))
    variants=read(root/"Pruefstand.json")["variants"]
    if nature_details:
        assert [v["folder"] for v in variants]==["V01","V02"]
        assert all(v.get("fem") for v in variants)
    for v in variants:
        base=root/"Berechnung"/v["folder"]
        s=read(base/"Statik.json")
        j=s["review"].get("joints")
        if not j:
            assert not v.get("fem")
            continue
        data=read(base/"FEM"/"FEM.json")
        coverage=data["coverage"]
        assert coverage==v["fem"] and data["scope"]==v["review_scope"]
        assert coverage["benchmark_passed"] and data["preview_only"] and not coverage["used_for_deduction"]
        rows=data["positions"]
        checked=data["sections"]
        with (base/"FEM"/"FEM.csv").open("r", encoding="utf-8-sig", newline="") as stream:
            head,*table=csv.reader(stream,delimiter=";")
        assert coverage["positions"]==len(rows)==len(j["rows"])==len(table)
        assert len(checked)==coverage["sections"]
        names=set()
        tagged={}
        for entry in checked:
            model_values(entry,j["coldest"])
            for index in entry["positions"]:
                assert rows[index]["section"]==entry["id"]
                assert index not in tagged
                tagged[index]=entry
        below=0
        below_a11=0
        rated=0
        checked_a11=0
        uncertain=set()
        for ix,(p,old,raw) in enumerate(zip(rows,j["rows"],table,strict=True)):
            assert len(raw)==len(head)==39
            if p["a11_minimum"] is None:
                assert not raw[22]
            else:
                close(float(raw[22].replace(",",".")),p["a11_minimum"])
            assert all(p[k]==old[k] for k in ("id","place","token","detail","minimum"))
            assert raw[:3]==[p["id"],p["detail"],p.get("section") or ""] and raw[21]==p["place"]
            assert p["declared"]==old["surface"] and p["psi_in_balance"]==old["psi"]
            if ix not in tagged:
                assert not raw[23] and not raw[24] and p["below_a11"] is None
                assert p["reason"] and p["section"] is None and not raw[7] and not raw[13]
                continue
            names.add(p["detail"])
            value=tagged[ix]["results"]
            m=tagged[ix]["model"]
            if m.get("mount"):
                assert sum(1 for e in m["surface"]["edges"] if e["side"]=="inside" and e["r"]==0.13)==1
                installed(m,value,raw[25:])
            else:
                assert not any(raw[25:]) and not value.get("installation")
            temp=value["temperature"]["fine"]["surface"]["c"]
            close(float(raw[7].replace(",",".")),temp)
            close(float(raw[13].replace(",",".")),value["psi_external_w_mk"])
            assert raw[20]==value["model_sha256"]
            coarse=value["temperature"]["coarse"]["surface"]["c"]
            def split(limit):
                return value["converged"] and limit is not None and (temp<limit)!=(coarse<limit)
            surface_open=split(p["minimum"])
            deduction_open=split(p.get("a11_minimum"))
            if surface_open or deduction_open:
                assert p["reason"]==raw[3] and ("Netz" in raw[3] or "griglia" in raw[3])
                assert ("4.1" in raw[3])==surface_open and ("A.11" in raw[3])==deduction_open
                uncertain.add(p["section"])
            if value["converged"] and p["minimum"] is not None and not surface_open:
                assert p["below_minimum"]==(temp<p["minimum"])
                below+=int(p["below_minimum"])
                rated+=1
            else:
                assert p["below_minimum"] is None
            if value["converged"] and p.get("a11_minimum") is not None:
                close(float(raw[23].replace(",",".")),temp-p["a11_minimum"])
                if not deduction_open:
                    assert p["below_a11"]==(temp<p["a11_minimum"])
                    assert raw[24] in (("Ja","Sì") if p["below_a11"] else ("Nein","No"))
                    checked_a11+=1
                    below_a11+=int(p["below_a11"])
                else:
                    assert not raw[24] and p["below_a11"] is None
            else:
                assert not raw[24] and p["below_a11"] is None
        assert coverage["calculated"]==len(tagged)==coverage["positions"]-coverage["skipped"]
        assert coverage["converged"]==sum(int(e["results"]["converged"]) for e in tagged.values())
        assert below==coverage["below_minimum"]
        assert coverage["compared"]==rated and coverage["below_a11"]==below_a11
        assert coverage["a11_compared"]==checked_a11
        audit_soil(data,base,root/"Plaene"/v["folder"],s,raft)
        if strict:
            assert len(names)==(22 if v["folder"]=="V01" else 24)
            assert len(tagged)==coverage["converged"]==44
            assert all(not old["ground"] and not old["unheated"] for i,old in enumerate(j["rows"]) if i in tagged)
            # The same two-boundary section at the municipality reference height.
            # The temperature factor is independent of the imposed temperature span.
            assert s["elevation"] == {"reference_m": 262, "offset_m": 0, "building_m": 262}
            close(j["coldest"], -0.5)
            previous_te = -1.9719101123595506
            factor = (17.668545 - previous_te) / (20. - previous_te)
            actual = tagged[2]["results"]["temperature"]["fine"]["surface"]["c"]
            close(actual, j["coldest"] + factor * (20. - j["coldest"]), 1e-7)
            roof={i for i in tagged if j["rows"][i]["kind"]=="roof"}
            assert {rows[i]["id"] for i in roof}=={f"J-{i:04d}" for i in range(35,45)}
            expected=roof if v["folder"]=="V01" else set()
            assert checked_a11==44 and below_a11==len(expected)
            assert all(p["below_a11"]==(i in expected) for i,p in enumerate(rows) if i in tagged)
            assert rated==(4 if v["folder"]=="V01" else 44)
        if any(q["model"].get("span") for q in data["sections"]):
            audit_corners(data,root/"Plaene"/v["folder"],sliced=True)
        if strict or openings or raft or nature_details:
            audit_corners(data,root/"Plaene"/v["folder"])
        if nature_details:
            audit_nature_details(data,j,v["folder"]=="V02",base)
        if openings or nature_details:
            audit_openings(data,root/"Plaene"/v["folder"],use_pdf,nature_details)
        if use_pdf:
            import fitz
            with fitz.open(base/"FEM"/"FEM.pdf") as pdf:
                assert len(pdf)>len(checked)
                images=0
                text=""
                for page in pdf:
                    text+="\n"+page.get_text()
                    images+=sum(img["width"]==512 and img["height"]==400 for img in page.get_image_info())
                assert images==len(checked)
                assert all(row["id"] in text for row in rows if row["section"])
                for entry in checked:
                    assert entry["id"] in text and entry["results"]["model_sha256"][:24] in text
                if uncertain:
                    assert ("Grobes Netz" in text or "Griglia grossolana" in text)
                normalized="".join(text.split())
                for entry in checked:
                    m=entry["model"]
                    if not m.get("soil"):
                        continue
                    spec=m["soil"]["joint"]["spec"]
                    t=spec.get("wall_support") or spec.get("door_support")
                    if not t:
                        continue
                    seat,=(r for r in m["loss"]["regions"] if r["id"]=="T")
                    dx,dy=(1000*(b-a) for a,b in zip(seat["a"],seat["b"],strict=True))
                    dims=f"B{t['layer']}{dx:.1f}×{dy:.1f}{t['lambda']:.4f}".replace(".",",")
                    assert any(entry["id"]+k+dims in normalized for k in ("Wand","Parete","Schwelle","Soglia")), (entry["id"],dims)
                    assert "".join(t["source"].split()) in normalized
        print("BP-FEM",v["folder"],len(names),len(tagged),coverage["skipped"],rated,below,below_a11)


if __name__=="__main__":
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("root",type=Path)
    p.add_argument("--pdf", action="store_true")
    p.add_argument("--a11", action="store_true")
    p.add_argument("--openings", action="store_true")
    p.add_argument("--raft", action="store_true")
    p.add_argument("--nature-details", action="store_true",help="Haus am Hof, Nature with F2 and assumed installation")
    a=p.parse_args()
    if a.nature_details and (a.root.is_file() or a.a11 or a.openings or a.raft):
        p.error("--nature-details requires a separate example dossier")
    if a.root.is_file():
        benchmark(read(a.root))
    else:
        audit(a.root,a.pdf,a.a11,a.openings,a.raft,a.nature_details)
