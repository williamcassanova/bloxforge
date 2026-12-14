use super::*;
use std::collections::HashSet;
type V=[f32;3];
fn v3(v:Vector3)->V{[v.x,v.y,v.z]}
fn boolprop(d:&WeakDom,r:Ref,k:&str,default:bool)->bool{match prop(d,r,k){Some(Variant::Bool(v))=>v,_=>default}}
#[derive(Clone)]
struct Body{r:Ref,path:String,p:V,h:V,v:V,anchored:bool,solid:bool,contacts:u32}
fn partclass(s:&str)->bool{matches!(s,"Part"|"MeshPart"|"WedgePart"|"CornerWedgePart"|"SpawnLocation"|"TrussPart"|"UnionOperation")}
fn extents(c:CFrame,s:Vector3)->V{
 let r=[v3(c.orientation.x),v3(c.orientation.y),v3(c.orientation.z)];let half=[s.x/2.,s.y/2.,s.z/2.];
 std::array::from_fn(|i| (0..3).map(|k|r[i][k].abs()*half[k]).sum())
}
fn collect(d:&WeakDom)->Result<(Vec<Body>,usize)>{
 let ws=resolve(d,"Workspace")?;let mut joints=HashSet::new();
 for i in d.descendants_of(ws){
  if matches!(i.class.as_str(),"Motor6D"|"Weld"|"WeldConstraint"|"ManualWeld"|"Snap"|"Motor"){
   for k in ["Part0","Part1"]{if let Some(Variant::Ref(r))=prop(d,i.referent(),k){joints.insert(r);}}
  }
 }
 let mut b=Vec::new();let mut skipped=0;
 for i in d.descendants_of(ws){
  if !partclass(i.class.as_str()){continue;}
  let r=i.referent();let (c,s)=match (prop(d,r,"CFrame"),prop(d,r,"Size")){(Some(Variant::CFrame(c)),Some(Variant::Vector3(s)))=>(c,s),_=>{skipped+=1;continue;}};
  let p=v3(c.position);let h=extents(c,s);
  if !p.iter().chain(h.iter()).all(|v|v.is_finite())||h.iter().any(|v|*v<=0.){skipped+=1;continue;}
  let anchored=boolprop(d,r,"Anchored",false);
  if joints.contains(&r)&&!anchored{skipped+=1;continue;}
  let v=match prop(d,r,"AssemblyLinearVelocity"){Some(Variant::Vector3(v))=>v3(v),_=>[0.;3]};
  b.push(Body{r,path:d.full_path_of(r,"/"),p,h,v,anchored,solid:boolprop(d,r,"CanCollide",true),contacts:0});
 }
 Ok((b,skipped))
}
fn overlaps_axis(a:&Body,b:&Body,k:usize)->bool{
 (a.p[k]-b.p[k]).abs()<a.h[k]+b.h[k]-0.0001
}
fn sweep(a:&mut Body,other:&Body,k:usize,delta:&mut f32)->bool{
 if !a.solid||!other.solid||!(0..3).filter(|i|*i!=k).all(|i|overlaps_axis(a,other,i)){return false;}
 let dist=other.p[k]-a.p[k];let sum=a.h[k]+other.h[k];
 if *delta>0.&&dist>=sum-0.0001&&*delta>dist-sum{
  *delta=(dist-sum).max(0.);true
 }else if *delta<0.&&dist<=-sum+0.0001&&*delta<dist+sum{
  *delta=(dist+sum).min(0.);true
 }else{false}
}
pub fn simulate(d:&WeakDom,a:&[String])->Result<()>{
 let secs=num(opt(a,"--seconds","3"))?;let gravity=num(opt(a,"--gravity","196.2"))?;let bounce=num(opt(a,"--bounce","0"))?;
 ensure!((0.01..=15.).contains(&secs)&&(0.0..=1000.).contains(&gravity)&&(0.0..=1.).contains(&bounce),"simulation bounds: seconds 0.01..15, gravity 0..1000, bounce 0..1");
 let (mut bodies,skipped)=collect(d)?;
 let static_bodies:Vec<_>=bodies.iter().filter(|b|b.anchored).cloned().collect();
 let count=bodies.iter().filter(|b|!b.anchored).count();
 ensure!(count<=128&&static_bodies.len()<=10000,"simulation limits 128 moving, 10000 static");
 let steps=(secs*120.).ceil()as usize;ensure!(count.saturating_mul(static_bodies.len()).saturating_mul(steps)<=30_000_000,"simulation work budget exceeded; shorten duration");
 let dt=1./120.;let initial:BTreeMap<_,_>=bodies.iter().filter(|b|!b.anchored).map(|b|(b.path.clone(),b.p)).collect();
 let mut penetrating=0usize;
 for b in bodies.iter().filter(|b|!b.anchored&&b.solid){if static_bodies.iter().any(|s|s.solid&&(0..3).all(|k|overlaps_axis(b,s,k))){penetrating+=1;}}
 for _ in 0..steps{
  for body in bodies.iter_mut().filter(|b|!b.anchored){
   body.v[1]-=gravity*dt;
   for k in [1usize,0,2]{
    let mut delta=body.v[k]*dt;let mut contact=false;
    for other in &static_bodies{if sweep(body,other,k,&mut delta){contact=true;}}
    body.p[k]+=delta;
    if contact{body.contacts+=1;body.v[k]=if body.v[k].abs()*bounce<gravity*dt*1.1+0.01{0.}else{-body.v[k]*bounce};}
   }
  }
 }
 let final_bodies:Vec<_>=bodies.iter().filter(|b|!b.anchored).map(|b|json!({"path":b.path,"initial_position":initial.get(&b.path),"position":b.p,"velocity":b.v,"contacts":b.contacts})).collect();
 let j=json!({"solver":"3D moving AABB versus static AABB, swept axes, 120 Hz","steps":steps,"seconds":steps as f32*dt,"static_parts":static_bodies.len(),"dynamic_parts":count,"excluded":skipped,"initial_overlaps":penetrating,"bodies":final_bodies,"limitations":["No rigid-body rotation, dynamic-dynamic collisions, joints or terrain voxels","Existing overlaps are reported, not resolved","Rotated parts and meshes use conservative axis-aligned bounds","Does not execute Roblox scripts"]});
 if let Some(out)=a.iter().position(|s|s=="--output").and_then(|i|a.get(i+1)){fs::write(out,serde_json::to_vec_pretty(&j)?)?;println!("Simulation report {out}");}
 else{println!("{}",serde_json::to_string_pretty(&j)?);}
 Ok(())
}
pub fn audit(d:&WeakDom,a:&[String])->Result<()>{
 let ws=resolve(d,"Workspace")?;let(b,skip)=collect(d)?;let mut warnings=Vec::new();let mut spawn=0;let mut scripts=0;let mut joints=0;
 for x in d.descendants(){
  let path=d.full_path_of(x.referent(),"/");
  match x.class.as_str(){
   "SpawnLocation"=>{spawn+=1;let p=v3(cf(d,x.referent()).position);let supported=b.iter().any(|s|s.anchored&&s.solid&&s.r!=x.referent()&&(s.p[0]-p[0]).abs()<=s.h[0]&&(s.p[2]-p[2]).abs()<=s.h[2]&&s.p[1]+s.h[1]<=p[1]+0.1&&p[1]-(s.p[1]+s.h[1])<8.);if !supported{warnings.push(format!("{path}: no static support detected (runtime terrain excluded)"));}},
   "Motor6D"=>{joints+=1;for k in ["Part0","Part1"]{if !matches!(prop(d,x.referent(),k),Some(Variant::Ref(r)) if r.is_some()&&d.get_by_ref(r).is_some()){warnings.push(format!("{path}: missing {k}"));}}},
   "Script"|"LocalScript"|"ModuleScript"=>{scripts+=1;if !matches!(prop(d,x.referent(),"Source"),Some(Variant::String(s)) if !s.trim().is_empty()){warnings.push(format!("{path}: empty Source"));}},
   _=>{}
  }
 }
 if spawn==0{warnings.push("No SpawnLocation instance".into());}
 if d.descendants_of(ws).any(|i|i.class.as_str()=="Terrain"){warnings.push("Terrain voxels/runtime generation not evaluated offline".into());}
 if skip>0{warnings.push(format!("{skip} parts excluded from physics (jointed or missing geometry)"));}
 let r=report(d);ensure!(r["errors"].as_array().unwrap().is_empty(),"structural validation failed: {}",r);
 if a.iter().any(|s|s=="--luau"){check_luau(d)?;}
 println!("{}",serde_json::to_string_pretty(&json!({"instances":r["instances"],"spawn_locations":spawn,"scripts":scripts,"motor6d":joints,"previewable_physics_parts":b.len(),"warnings":warnings,"scope":"offline static audit, not a Roblox playtest"}))?);Ok(())
}
pub fn test_luau(a:&[String])->Result<()>{
 let p=Path::new(arg(a,1)?);ensure!(p.is_file(),"test file not found");ensure!(fs::metadata(p)?.len()<2*1024*1024,"test too large");
 let home=PathBuf::from(env::var("HOME")?);let lune=lune_path(&home)?;fs::create_dir_all(home.join("bloxforge"))?;ensure!(lune.is_file(),"Lune unavailable");
 let job=home.join("bloxforge").join(format!("luau-unit-{}",std::process::id()));fs::create_dir(&job)?;
 let result=(||->Result<()>{
  fs::copy(p,job.join("test.luau"))?;
  println!("Executing explicitly supplied trusted test in Lune (not a security sandbox or Roblox runtime)");
  let status=Command::new("timeout").args(["20s","proot-distro","login","ubuntu","--bind",&format!("{}:/mnt/bftest",job.display()),"--bind",&format!("{}:/mnt/bftools",lune.parent().unwrap().display()),"--","/mnt/bftools/lune","run","/mnt/bftest/test.luau"]).status()?;
  ensure!(status.success(),"test returned {status}");println!("Luau unit test passed");Ok(())
 })();let _=fs::remove_dir_all(job);result
}
