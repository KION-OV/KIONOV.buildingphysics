//! Method of manufactured solutions with continuous, analytic volume sources.
//! These derivatives do not call production material, face or flux routines.
//! Spatial modes have homogeneous Neumann data on all external faces.
use super::*;
use serde_json::{json,Value};
use std::f64::consts::PI;
const LEN:f64=0.24;
const END:f64=2400.;
const LA:[f64;3]=[1.0,0.65,1.3];
const LV:[f64;3]=[1.0,1.4,0.5];
const LL:[f64;3]=[1.0,0.3,1.7];
struct Exact {
    state:[f64;2],
    source:[f64;2],
    t:f64,
    phi:f64,
}
// Write water and T as functions of f. Along axis j,
// div(A(f) grad f) = A f_jj + A' f_j².
fn exact(x:[f64;3],time:f64,dim:usize)->Exact{
    let scale=(-time/6000.).exp();
    let k=PI/LEN;
    let c=x.map(|z|(k*z).cos());
    let f=scale*c[..dim].iter().product::<f64>();
    let w=40.+6.*f;
    let t=20.+3.*f;
    let energy=(1_200_000.+4180.*w)*t;
    let ft=-f/6000.;
    let mut m=6.*ft;
    let mut q=(3.*(1_200_000.+4180.*w)+6.*4180.*t)*ft;
    let s=10_f64.powf(9.6-0.05*w)-1.;
    let a=-0.3*std::f64::consts::LN_10;
    let ds=a*(s+1.);
    let dds=a*ds;
    let kelvin=461_500.*(t+273.15);
    let dk=3.*461_500.;
    let phi=(-s/kelvin).exp();
    let pv=phi*610.5*(17.2694*t/(237.29+t)).exp();
    let ct=17.2694*237.29;
    let dlog=3.*ct/(237.29+t).powi(2)-ds/kelvin+s*dk/kelvin.powi(2);
    let ddlog=-18.*ct/(237.29+t).powi(3)-dds/kelvin+2.*ds*dk/kelvin.powi(2)-2.*s*dk.powi(2)/kelvin.powi(3);
    let dp=pv*dlog;
    let ddp=pv*(ddlog+dlog*dlog);
    for j in 0..dim{
        let mut grad=-k*(k*x[j]).sin()*scale;
        for l in 0..dim{if j!=l{grad*=c[l];}}
        let lap=-k*k*f;
        let l=1.0e-13*LL[j]*ds;
        let dl=1.0e-13*LL[j]*dds;
        let v=-4.0e-11*LV[j]*dp;
        let dv=-4.0e-11*LV[j]*ddp;
        let heat=-0.45*LA[j]*3.+4180.*t*l+(2_500_800.+1850.*t)*v;
        let dh=4180.*(3.*l+t*dl)+1850.*3.*v+(2_500_800.+1850.*t)*dv;
        m+=(l+v)*lap+(dl+dv)*grad.powi(2);
        q+=heat*lap+dh*grad.powi(2);
    }
    Exact{state:[w,energy*1e-6],source:[m,q*1e-6],t,phi}
}
fn sample(dim:usize,n:usize,local:bool,steps:usize)->Result<Value>{
    let mut p=Project::demo()?;
    p.layers.clear();p.is_3d=dim==3;p.gravity=false;
    p.physics=crate::project::Physics{thermal:false,faces:true,kelvin:true};
    p.boundaries=std::array::from_fn(|_|Boundary::new(Kind::Sealed));
    p.axes=std::array::from_fn(|j|if j<dim{(0..=n).map(|k|LEN*k as f64/n as f64).collect()}else{vec![0.,1.]});
    p.cells=vec![Some(0);n.pow(dim as u32)];
    if local{p.zones=vec![crate::tree::Zone{lo:[0.;3],hi:[LEN*0.5,LEN,1.],depth:1}];}
    p.materials.truncate(1);
    let mat=&mut p.materials[0];
    mat.density=1200.;mat.heat_capacity=1000.;mat.lambda_dry=0.45;
    mat.lambda_slope=0.;mat.lambda_temperature_slope=0.;mat.thermal_table=None;
    mat.lambda_by_rh=false;mat.lambda_rh.clear();mat.adsorption.clear();
    mat.thermal_axes=LA;mat.liquid_axes=LL;mat.vapor_axes=LV;
    mat.retention=vec![[0.,192.],[9.6,0.]];
    mat.liquid=vec![[0.,-13.],[192.,-13.]];
    mat.vapor=Some(vec![[0.,(4.0e-11_f64).log10()],[192.,(4.0e-11_f64).log10()]]);
    let domain=Domain::new(&p,false)?;
    let loads=domain.loads(None,0.,0.);
    let locations=domain.leaves.iter().map(|l|std::array::from_fn(|j|0.5*(l.lo[j]+l.hi[j]))).collect::<Vec<_>>();
    let mut y=locations.iter().flat_map(|&x|exact(x,0.,dim).state).collect::<Vec<_>>();
    let mut expected=domain.totals(&y);
    let dt=END/steps as f64;
    let mut max_error=[0_f64;3];let mut rms=[0_f64;3];
    let volume=domain.cells.iter().map(|c|c.volume).sum::<f64>();
    for r in 1..=steps{
        for (i,&x) in locations.iter().enumerate(){
            let e=exact(x,r as f64*dt,dim);
            for j in 0..2{
                y[2*i+j]+=dt*e.source[j];expected[j]+=domain.cells[i].volume*dt*e.source[j];
            }
        }
        let Some((next,_))=domain.step(&y,&loads,dt)else{bail!("MMS {dim}D n={n}, Schritt {r} nicht konvergiert");};
        y=next;
    }
    for (i,&x) in locations.iter().enumerate(){
        let e=exact(x,END,dim);
        let [t,phi,w]=domain.observe(&y,i);
        for (j,delta) in [t-e.t,phi-100.*e.phi,w-e.state[0]].into_iter().enumerate(){
            max_error[j]=max_error[j].max(delta.abs());rms[j]+=delta*delta*domain.cells[i].volume/volume;
        }
    }
    let final_=domain.totals(&y);
    let drift=[(final_[0]-expected[0])/volume,1e6*(final_[1]-expected[1])/volume];
    Ok(json!({"dim":dim,"local":local,"cells":domain.cells.len(),"n":n,"steps":steps,"dt_s":dt,
        "max":max_error,"rmse":rms.map(f64::sqrt),"balance_kg_m3_J_m3":drift}))
}
pub fn audit()->Result<Value>{
    let mut rows=Vec::new();let mut pass=true;
    for dim in [2,3]{
        for local in [false,true]{
            let mut cases=Vec::new();let mut orders=vec![];let mut previous:Option<[f64;3]>=None;
            for n in [4usize,8,16]{
                let v=sample(dim,n,local,n*n/4)?;
                let error:[f64;3]=serde_json::from_value(v["rmse"].clone())?;
                if let Some(old)=previous{
                    let order:[f64;3]=std::array::from_fn(|j|(old[j]/error[j]).log2());
                    pass&=order.iter().all(|p|p.is_finite() && *p>0.6);
                    orders.push(order);
                }
                let b:[f64;2]=serde_json::from_value(v["balance_kg_m3_J_m3"].clone())?;
                pass&=b[0].abs()<1e-6 && b[1].abs()<1.0;
                previous=Some(error);
                cases.push(v);
            }
            rows.push(json!({"dim":dim,"local":local,"cases":cases,"orders":orders}));
        }
    }
    Ok(json!({"passed":pass,"summary":"Gekoppelte analytische Lösung mit Quellen, je drei Netze in 2D und 3D",
        "metrics":["T_K","RH_pp","w_kg_m3"],"cases":rows}))
}
#[test]
fn coupled_source_refines()->Result<()>{
    let a=sample(2,4,true,4)?;
    let b=sample(2,8,true,16)?;
    for j in 0..3{assert!(b["rmse"][j].as_f64().unwrap()<a["rmse"][j].as_f64().unwrap());}
    Ok(())
}
