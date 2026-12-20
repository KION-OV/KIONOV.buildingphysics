// Orthogonal quarter-domain for a 600 mm square plate. Symmetry at Y=Z=0.
// The first x-line contains the central probe locations. Sensor reconstruction
// in grid_with_start uses this line only. Inventories include every x-line.
#[derive(Clone,Copy,Debug,PartialEq)]
enum Surround { Mirror, Xps, Dense, Isolated, Narrow, Wide }
#[derive(Clone,Copy)]
struct FrameSpec { kind: Surround, transverse: usize }
impl FrameSpec {
    fn side(self) -> f64 {
        match self.kind { Surround::Mirror=>0., Surround::Narrow=>0.04, Surround::Wide=>0.12, _=>0.08 }
    }
    fn axis(self) -> Vec<f64> {
        let mut a=match self.transverse {
            1=>vec![0.,0.21,0.3],
            2=>vec![0.,0.15,0.25,0.30],
            3=>vec![0.,0.09,0.18,0.24,0.28,0.30],
            _=>unreachable!()
        };
        if self.side()>0. {
            for j in 1..=self.transverse {
                a.push(0.30+self.side()*j as f64/self.transverse as f64);
            }
        }
        a
    }
    fn add(self,p:&mut Project,n:usize)->Result<()> {
        p.is_3d=true;
        p.axes[1]=self.axis();
        p.axes[2]=self.axis();
        p.layers.clear();
        p.gravity=false;
        if self.kind!=Surround::Mirror {
            for i in 0..3 {
                p.materials.push(xps(i, self.kind==Surround::Dense)?);
                // Only vapour and heat can cross the lateral bonded joint.
                p.contacts.push(crate::project::Contact{pair:[i,i+3],thermal:0.,
                    vapor: if self.kind==Surround::Isolated {1e18} else {0.},liquid:1e30});
                if i>0 {
                    // A continuous sealing strip between consecutive frames.
                    p.contacts.push(crate::project::Contact{pair:[i+2,i+3],thermal:0.,vapor:1e18,liquid:1e30});
                }
            }
        }
        let shape=p.shape();
        p.cells=(0..shape.iter().product()).map(|r|{
            let [x,y,z]=coordinates(shape,r);
            Some(x/n+if p.axes[1][y]>=0.30 || p.axes[2][z]>=0.30 {3}else{0})
        }).collect();
        p.validate()
    }
}
// Published comparison material, NOT a measurement of the actual KU frames.
fn xps(layer:usize,dense:bool)->Result<Material>{
    let mu:f64=if dense{170.56}else{79.};
    let delta=(crate::material::DELTA_AIR/mu).log10();
    let data:[[f64;2];9]=[[1.,7.77],[0.999,7.09],[0.99,3.94],[0.97,1.95],[0.90,0.66],[0.80,0.31],[0.5,0.08],[0.10,0.009],[1e-10,0.]];
    let retention:Vec<_>=data.iter().map(|&[rh,w]|[(1.-crate::material::KELVIN*rh.ln()).log10(),w]).collect();
    let m:Material=serde_json::from_value(json!({"name":format!("XPS {}",layer+1),"density":28.6,"heat_capacity":1470.,
        "source":"https://doi.org/10.3390/buildings10120236 · Tabellen A3 und A4 · Vergleichsmaterial, keine KU-Rahmenmessung",
        "lambda_dry":0.025,"lambda_temperature_slope":0.0002,"mu":mu,"retention":retention,
        "vapor":[[0.,delta],[1000.,delta]],"liquid":[[0.,-55.],[1000.,-55.]]}))?;
    m.validate()?;
    Ok(m)
}
const QUARTER: f64=0.09;
fn panel_masses(p:&Project,dom:&Domain,y:&[f64])->[f64;6] {
    let mut m=[0.;6];
    for (i,c) in dom.leaves.iter().enumerate() {
        m[p.cells[c.root].unwrap()]+=c.volume()*y[2*i]/QUARTER;
    }
    m
}
fn frame_view(dom:&Domain,state:&[f64],hour:usize)->solver::Frame {
    let mut fields=vec![None;dom.leaves.len()];
    for (i,f) in dom.fields(state){fields[i]=Some(f);}
    solver::Frame{moving_leaves:vec![],fields, water_kg:dom.totals(state)[0],local:vec![],
        time:DateTime::<Utc>::UNIX_EPOCH + chrono::Duration::seconds((3600*hour).saturating_sub(1800) as i64)}
}
fn framed_opening(p:&Project,case:usize,dom:&Domain,state:&[f64],n:usize,stamp:(usize,usize))->Result<ScaleResult>{
    let mut out=state.to_vec();
    let mut budget=Balance::default();
    let mut count=0;
    let mut layers=Vec::new();
    let before=panel_masses(p,dom,state);
    let initial=dom.totals(state);
    for a in 0..3 {
        let mut q=p.clone();
        q.axes[0]=p.axes[0][a*n..=a*n+n].iter().map(|x|x-p.axes[0][a*n]).collect();
        q.cells=p.cells.chunks_exact(3*n).flat_map(|line|line[a*n..a*n+n].iter().copied()).collect();
        let mut b=Boundary::new(Kind::Indoor);
        b.h=3.;b.beta=2.31e-8;b.emissivity=0.9;
        q.boundaries[0]=b.clone(); q.boundaries[1]=b;
        if (case==3 && a==0)||(case==4 && a==1) {
            let face=&mut q.boundaries[0];
            face.beta=1./(1./face.beta+1./foil_beta());face.emissivity=0.05;
        }
        let piece=Domain::new(&q,false)?;
        let mut y=vec![0.;2*q.cells.len()];
        for (r,chunk) in y.chunks_exact_mut(2*n).enumerate() {
            let k=(3*r+a)*n;
            chunk.copy_from_slice(&state[2*k..2*(k+n)]);
            piece.copy_layer_history(r*n,dom,k,n)?;
        }
        let mut loads=piece.loads(None,0.,0.);
        for l in &mut loads[..2]{l.t=20.;l.rh=0.5;}
        for _ in 0..30 {count+=piece.advance(&mut y,&loads,30.,&mut budget)?;}
        let m=panel_masses(&q,&piece,&y);
        layers.push(json!({"material":p.materials[a].name,"before":before[a],"before_frame":before[a+3],
            "weighed":m[a],"weighed_frame":m[a+3]}));
        for (r,chunk) in y.chunks_exact(2*n).enumerate() {
            let k=(3*r+a)*n;
            out[2*k..2*(k+n)].copy_from_slice(chunk);
            if stamp.0!=1440 { dom.copy_layer_history(k,&piece,r*n,n)?; }
        }
    }
    let end=dom.totals(&out);
    let dm=end[0]-initial[0]-budget.mass;
    let de=(end[1]-initial[1]-budget.heat_mj)*1e6;
    ensure!(dm.abs()<1e-7 && de.abs()<0.1,"Bilanz bei Rahmenentnahme");
    Ok(ScaleResult{observations:json!({"nominal_hour":stamp.0,"cut_hour":stamp.1,"layers":layers,
        "mass_error_kg":dm,"heat_error_j":de}),reassembled:out,balances:budget,count})
}
pub fn frame_case(case:usize,n:usize,steps:usize,variant:&str,transverse:usize)->Result<Value>{
    ensure!((4..=64).contains(&n)&&(1..=8).contains(&steps)&&(1..=3).contains(&transverse),"Auflösung außerhalb der Grenzen");
    let kind=match variant {
        "mirror"=>Surround::Mirror,"xps"=>Surround::Xps,"dense"=>Surround::Dense,
        "isolated"=>Surround::Isolated,"narrow"=>Surround::Narrow,"wide"=>Surround::Wide,
        _=>anyhow::bail!("mirror, xps, dense, isolated, narrow oder wide")
    };
    grid_with_start(n,steps,case,false,82,true,None,Some(FrameSpec{kind,transverse}))
}
fn frame_audit()->Result<Value>{
    let mut max:f64=0.;
    let mut drift:f64=0.;
    for level in 1..=3 {
        let mut p=slab([uniform(0.3,12),vec![0.,1.],vec![0.,1.]],false)?;
        p.materials=scale_materials()?;
        p.physics=crate::project::Physics::coupled();
        FrameSpec{kind:Surround::Xps,transverse:level}.add(&mut p,4)?;
        let d=Domain::new(&p,false)?;
        let state=d.initial(20.,50.);
        let m=panel_masses(&p,&d,&state);
        max=max.max((m.iter().sum::<f64>()*QUARTER-d.totals(&state)[0]).abs());
        for v in &m[3..]{max=max.max((v*QUARTER-0.08*0.1*(0.38_f64.powi(2)-QUARTER)).abs());}
        let o=framed_opening(&p,1,&d,&state,4,OPENINGS[0])?;
        for (x,y) in state.iter().zip(o.reassembled){drift=drift.max((x-y).abs());}
    }
    Ok(json!({"passed":max<1e-10 && drift<1e-6,"mass_error_kg":max,"max_change":drift,
        "summary":"Drei 3D-Netze · XPS-Volumen, Wassermassen, Öffnung bei gleichem Klima"}))
}
