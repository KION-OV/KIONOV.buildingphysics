//! Liquid inventory stored on the exposed surface, kg/m², with sensible heat.
//! The water at the old temperature enters the zero-volume interface during
//! the implicit trial. Unused water exits at Ts, first to storage then runoff.
use super::*;
use serde_json::{Value,json};
#[derive(Clone,Copy,Debug,Default,PartialEq)]
pub(super) struct Film {pub mass:f64,pub t:f64}

impl Domain {
    pub(super) fn film_stock(&self,i:usize)->f64 {
        self.films.get(i).map_or(0.,|f|f.get().mass)
    }
    pub(super) fn film_rate(&self,s:&Surface)->Film {
        let dt=self.trial_dt.get();
        if dt<=0. || self.films.is_empty(){return Film::default();}
        let mut f=self.films[s.index].get();
        f.mass/=dt;
        f
    }
    // Called only for a converged candidate, never during Newton perturbations.
    pub(super) fn film_trial(&self,y:&[f64],loads:&[Load],dt:f64)->Vec<Film> {
        if self.films.is_empty(){return vec![];}
        let old=self.trial_dt.replace(dt);
        let field=self.locals(y);
        let mut next=vec![Film::default();self.faces.len()];
        for s in &self.faces {
            let cap=self.conditions[s.bc].film_capacity;
            if cap==0.{continue;}
            let l=loads[s.bc];
            let node=self.outer(s,field[s.i],l);
            let remaining=self.film_stock(s.index)+dt*(l.available-node.rain);
            next[s.index]=Film{mass:remaining.clamp(0.,cap),t:node.t};
        }
        self.trial_dt.set(old);
        next
    }
    pub(super) fn accept_film(&self,next:&[Film],dt:f64,rate:&mut Balance) {
        for ((slot,f),s) in self.films.iter().zip(next).zip(&self.faces){
            let old=slot.replace(*f);
            let storage=(f.mass-old.mass)*s.area/dt;
            rate.film_change+=storage;
            rate.film_energy_mj+=s.area*CW*(f.mass*f.t-old.mass*old.t)/(MEGA*dt);
            rate.runoff-=storage;
        }
    }
}

pub fn audit()->Result<Value>{
    let mut p=Project::demo()?;
    p.layers.clear();
    p.is_3d=false;
    p.gravity=false;
    p.axes=[vec![0.,0.04],vec![0.,1.],vec![0.,1.]];
    p.cells=vec![Some(0)];
    p.boundaries=std::array::from_fn(|_|Boundary::new(Kind::Sealed));
    let mut b=Boundary::new(Kind::Outdoor);
    b.film_capacity=0.1;
    b.beta=2e-8;
    b.h=12.;
    b.t=20.;
    b.rh=100.;
    p.boundaries[0]=b;
    let m=&mut p.materials[0];
    m.liquid=vec![[0.,-50.],[1000.,-50.]];
    m.vapor=Some(vec![[0.,-50.],[1000.,-50.]]);
    m.adsorption.clear();
    let d=Domain::new(&p,false)?;
    let mut y=d.initial(20.,50.);
    let start=d.totals(&y);
    let mut l=d.loads(None,0.,0.);
    let mut budget=Balance::default();
    l[0].incident=0.0004;
    l[0].available=0.0003;
    let _=d.step(&y,&l,600.);
    let transactional=d.film_stock(0)==0.;
    d.advance(&mut y,&l,600.,&mut budget)?;
    let stored=d.film_stock(0);
    let runoff=budget.runoff;
    l[0].available=0.;l[0].incident=0.;l[0].rh=0.35;
    for _ in 0..24 { d.advance(&mut y,&l,600.,&mut budget)?; }
    let end=d.totals(&y);
    let remaining=d.film_stock(0);
    let mass=end[0]-start[0]+remaining-budget.rain_incident+budget.runoff-budget.vapor_in+budget.vapor_out;
    let energy=(end[1]-start[1]-budget.heat_mj)*MEGA;
    let pass=transactional && (stored-0.1).abs()<1e-8 && (runoff-0.14).abs()<1e-8 &&
      remaining<1e-9 && (budget.vapor_out-0.1).abs()<1e-7 && mass.abs()<1e-7 && energy.abs()<0.5;
    Ok(json!({"passed":pass,"summary":format!("Film {stored:.4} kg/m² · Ablauf {runoff:.4} kg/m² · Verdunstung {:.4} kg/m²",budget.vapor_out),
        "trial_unchanged":transactional,"initial_rain_kg_m2":budget.rain_incident,"stock_after_pulse":stored,
        "runoff":budget.runoff,"remaining":remaining,"evaporation":budget.vapor_out,
        "mass_residual":mass,"energy_residual_J":energy}))
}
#[test]
fn film_balance(){
    let result=audit().unwrap();
    assert_eq!(result["passed"],true,"{result}");
}
