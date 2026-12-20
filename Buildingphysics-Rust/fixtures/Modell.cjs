// Read-only conversion of the local demonstration plan to analytical geometry.
// Rebuild input DATA only. There is no dependency on the plan or solver at runtime.
const fs=require('node:fs'), crypto=require('node:crypto');
process.chdir(__dirname);
const src=fs.readFileSync('../../Plan-Rust/Test/Pilot/Beispiel/Hof.json');
const digest=crypto.createHash('sha256').update(src).digest('hex');
if(digest!=='e34d85fdcdd1c3ce9a7c086ebc6d554961328655364afda8fe64f95069edfc9b')throw Error('Musterrevision A prüfen');
const plan=JSON.parse(src),meta=plan.cad_ng.meta,{records}=plan.cad_ng.rooms;
const zones=[],faces=[],horizontal=[];
let z=0;
for(const [floor,level] of plan.cad_ng.house.levels.entries()){
 const parts=floor===0?plan.items:level.plan.items;
 const rooms=records.filter(r=>r.ix===floor);
 const offset=zones.length;
 // Room contours in plan axes. Clear areas come from the separate CAD records.
 const polys=[
 [[0,0],[5.6,0],[5.6,3.25],[0,3.25]],
 [[5.6,0],[8,0],[8,3.25],[5.6,3.25]],
 [[8,2],[12,2],[12,8],[7.2,8],[7.2,4.75],[0,4.75],[0,3.25],[8,3.25]],
 [[0,4.75],[floor?7.2:3.6,4.75],[floor?7.2:3.6,8],[0,8]],
 [[3.6,4.75],[7.2,4.75],[7.2,8],[3.6,8]]];
 const point=([x,y])=>({x,y});
 const at=(x,y)=>{const i=polys.slice(0,rooms.length).findIndex(p=>p.reduce((hit,[a,b],j)=>{const [u,v]=p[(j+1)%p.length];return (b>y)!==(v>y)&&x<(u-a)*(y-b)/(v-b)+a?!hit:hit},false));return i===-1?null:offset+i};
 for(const [i,r] of rooms.entries()){
  const contour=polys[i].map(point);
  zones.push({id:r.key,floor,name:r.info.number+' · '+r.info.name,usage:r.info.usage,z,height:level.clear,area:r.last_area,volume:r.last_area*level.clear,contour,axes:contour,inside:true});
  if(!floor)horizontal.push({junction:false,from:i,to:null,top:false,area:r.last_area});
  else {
   horizontal.push({junction:false,from:offset+i,to:null,top:true,area:r.last_area});
   for(const k of i===3?[3,4]:[i])horizontal.push({junction:false,from:k,to:offset+i,top:true,area:Math.min(zones[k].area,r.last_area)});
  }
 }
 for(const wall of parts.filter(p=>p.kind==='wall')){
  const {a,b,id}=wall,len=Math.hypot(b.x-a.x,b.y-a.y),dx=(b.x-a.x)/len,dy=(b.y-a.y)/len;
  const along=q=>(q.x-a.x)*dx+(q.y-a.y)*dy, pos=d=>({x:a.x+dx*d,y:a.y+dy*d});
  const splits=[0,len];
  for(const w of parts.filter(p=>p.kind==='wall'&&p.id!==id))for(const q of [w.a,w.b]){
   const d=along(q);if(d>1e-6&&d<len-1e-6&&Math.abs((q.x-a.x)*dy-(q.y-a.y)*dx)<1e-6)splits.push(d);
  }
  splits.sort((x,y)=>x-y);
  for(let i=1;i<splits.length;i++){
   const lo=splits[i-1],hi=splits[i];if(hi-lo<1e-6)continue;
   const mid=pos((lo+hi)/2);
   let from=at(mid.x-dy*.02,mid.y+dx*.02),to=at(mid.x+dy*.02,mid.y-dx*.02);
   if(from===to)continue;
   let dir=1;if(from===null){from=to;to=null;dir=-1}
   const openings=parts.filter(p=>p.host===id&&along(p.a)>lo-1e-6&&along(p.a)<hi+1e-6).map(p=>({id:p.id,token:'item/'+p.id,kind:p.kind,a:p.a,b:p.b,sill:p.sill,height:p.height,area:Math.hypot(p.b.x-p.a.x,p.b.y-p.a.y)*p.height}));
   const gross=(hi-lo)*wall.height,outward={x:dir*dy,y:-dir*dx};
   faces.push({wall:id,token:'item/'+id,from,to,a:pos(lo),b:pos(hi),outward,plan_angle_deg:(Math.atan2(outward.x,outward.y)*180/Math.PI+360)%360,thickness:wall.thick,gross,opaque:gross-openings.reduce((v,o)=>v+o.area,0),openings})
  }
 }
 z+=level.clear+level.plate.slab+level.plate.finish
}
const data={schema:'KIONOV.plan Studie 1',origin:'KIONOV-MUSTER-HOF · CAD-Daten, räumliche Aufteilung im Musteradapter',meta,stale:false,model:{revision:meta.revision,fingerprint:digest,zones,faces,horizontal,gaps:[]},face_azimuth_deg:faces.map(f=>f.plan_angle_deg),open_inputs:['north','materials','use']};
fs.writeFileSync('Haus-am-Hof.plan.json',JSON.stringify(data,null,2));
console.log(zones.length,faces.length,faces.flatMap(x=>x.openings).length);
const archive=JSON.parse(fs.readFileSync('../../../../Hygro3D/Bozen-2020-2022.hygro.json'));
if(archive.version!==2||archive.materials.length!==3)throw Error('Materialbestand prüfen');
fs.writeFileSync('Materialdaten.json',JSON.stringify(archive.materials));
