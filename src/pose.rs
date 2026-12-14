use super::*;
type V=[f32;3];
type M=[V;3];
fn a(v:Vector3)->V{[v.x,v.y,v.z]}
fn v(x:V)->Vector3{Vector3::new(x[0],x[1],x[2])}
fn rows(c:CFrame)->M{[a(c.orientation.x),a(c.orientation.y),a(c.orientation.z)]}
fn dot(x:V,y:V)->f32{(0..3).map(|i|x[i]*y[i]).sum()}
fn plus(x:V,y:V)->V{std::array::from_fn(|i|x[i]+y[i])}
fn sub(x:V,y:V)->V{std::array::from_fn(|i|x[i]-y[i])}
fn mul(x:V,f:f32)->V{x.map(|v|v*f)}
fn cross(x:V,y:V)->V{[x[1]*y[2]-x[2]*y[1],x[2]*y[0]-x[0]*y[2],x[0]*y[1]-x[1]*y[0]]}
fn norm(x:V)->V{mul(x,1./dot(x,x).sqrt().max(1e-8))}
fn tr(m:M)->M{std::array::from_fn(|i|std::array::from_fn(|j|m[j][i]))}
fn mv(m:M,x:V)->V{m.map(|r|dot(r,x))}
fn mm(x:M,y:M)->M{let y=tr(y);std::array::from_fn(|i|std::array::from_fn(|j|dot(x[i],y[j])))}
fn frame(p:V,m:M)->CFrame{CFrame::new(v(p),Matrix3::new(v(m[0]),v(m[1]),v(m[2])))}
fn compose(x:CFrame,y:CFrame)->CFrame{frame(plus(a(x.position),mv(rows(x),a(y.position))),mm(rows(x),rows(y)))}
fn inv(x:CFrame)->CFrame{let m=tr(rows(x));frame(mv(m,mul(a(x.position),-1.)),m)}
fn mix(x:CFrame,y:CFrame,t:f32)->CFrame{
 let p=plus(mul(a(x.position),1.-t),mul(a(y.position),t));
 let m=rows(x);let n=rows(y);
 let r0=norm(plus(mul(m[0],1.-t),mul(n[0],t)));
 let r1=plus(mul(m[1],1.-t),mul(n[1],t));let r1=norm(sub(r1,mul(r0,dot(r0,r1))));
 let r2=cross(r0,r1);
 if dot(r2,r2)<0.9{return if t<0.5{x}else{y};}
 frame(p,[r0,r1,r2])
}
fn cprop(d:&WeakDom,r:Ref,k:&str)->CFrame{match prop(d,r,k){Some(Variant::CFrame(c))=>c,_=>CFrame::identity()}}
fn poses(d:&WeakDom,k:Ref)->BTreeMap<String,CFrame>{
 d.descendants_of(k).filter(|x|x.class.as_str()=="Pose").map(|x|(x.name.clone(),cprop(d,x.referent(),"CFrame"))).collect()
}
pub fn sample(d:&mut WeakDom,a:&[String])->Result<()>{
 let rigpath=arg(a,2)?;let rig=resolve(d,rigpath)?;let seq=resolve(d,&format!("{rigpath}/{}",arg(a,3)?))?;
 ensure!(get(d,seq).class.as_str()=="KeyframeSequence","expected KeyframeSequence");
 let mut keys:Vec<_>=get(d,seq).children().iter().filter_map(|r|match prop(d,*r,"Time"){Some(Variant::Float32(t)) if t.is_finite()=>Some((t,*r)),_=>None}).collect();
 ensure!(!keys.is_empty(),"empty animation");keys.sort_by(|x,y|x.0.total_cmp(&y.0));
 let time=num(opt(a,"--time","0"))?.clamp(keys[0].0,keys.last().unwrap().0);
 let hi=keys.iter().position(|k|k.0>=time).unwrap_or(keys.len()-1);let lo=hi.saturating_sub(1);
 let x=poses(d,keys[lo].1);let y=poses(d,keys[hi].1);let t=if hi==lo||keys[hi].0==keys[lo].0{0.}else{(time-keys[lo].0)/(keys[hi].0-keys[lo].0)};
 let root=resolve(d,&format!("{rigpath}/HumanoidRootPart"))?;let mut solved=std::collections::HashSet::from([root]);
 let mut joints=Vec::new();for i in d.descendants_of(rig){
  if i.class.as_str()=="Motor6D"{let r=i.referent();if let (Some(Variant::Ref(p)),Some(Variant::Ref(q)))=(prop(d,r,"Part0"),prop(d,r,"Part1")){
   if d.get_by_ref(p).is_some()&&d.get_by_ref(q).is_some(){joints.push((p,q,cprop(d,r,"C0"),cprop(d,r,"C1")));}}}
 }
 for _ in 0..joints.len(){
  let mut changed=false;
  for &(p,q,c0,c1) in &joints{
   if !solved.contains(&p)||solved.contains(&q){continue;}
   let n=&get(d,q).name;
   let local=mix(*x.get(n).unwrap_or(&CFrame::identity()),*y.get(n).unwrap_or(&CFrame::identity()),t);
   let world=compose(compose(compose(cf(d,p),c0),local),inv(c1));
   assign(d,q,"CFrame",world.into());solved.insert(q);changed=true;
  }
  if !changed{break;}
 }
 ensure!(solved.len()>1,"no connected joints");
 println!("Sampled pose at {time:.3}s | {} connected parts | approximate rotation interpolation; no Roblox playback",solved.len());
 let mut args=a.to_vec();args.extend(["--root".into(),rigpath.into()]);
 if !a.iter().any(|s|s=="--output"||s.starts_with("--output=")){args.extend(["--output".into(),"pose.png".into()]);}
 mesh::render_place(d,&args)
}
