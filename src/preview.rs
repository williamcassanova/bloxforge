use super::*;
use std::fmt::Write as FmtWrite;
type V=[f32;3];
fn dot(a:V,b:V)->f32{a[0]*b[0]+a[1]*b[1]+a[2]*b[2]}
fn plus(a:V,b:V)->V{[a[0]+b[0],a[1]+b[1],a[2]+b[2]]}
fn arr(v:Vector3)->V{[v.x,v.y,v.z]}
fn project(v:V)->V{[dot(v,[0.707,0.,-0.707]),dot(v,[0.354,-0.866,0.354]),dot(v,[0.612,0.5,0.612])]}
pub fn render(d:&WeakDom,out:&Path,w:u32,h:u32)->Result<()>{
 ensure!((200..=4096).contains(&w)&&(200..=4096).contains(&h),"size 200..4096");ensure!(out.extension().and_then(|x|x.to_str())==Some("svg"),"preview currently writes SVG");
 let ws=resolve(d,"Workspace")?;
 let mut faces:Vec<(f32,Vec<V>,[u8;3])>=Vec::new();let mut lo=[f32::INFINITY;2];let mut hi=[f32::NEG_INFINITY;2];let mut parts=0;let mut proxies=0;
 for i in d.descendants_of(ws){
  let r=i.referent();let s=match prop(d,r,"Size"){Some(Variant::Vector3(v))=>v,_=>continue};
  let c=match prop(d,r,"CFrame"){Some(Variant::CFrame(v))=>v,_=>continue};
  if matches!(prop(d,r,"Transparency"),Some(Variant::Float32(t)) if t>=0.98){continue;}
  if !s.x.is_finite()||!s.y.is_finite()||!s.z.is_finite(){continue;}
  let col=match prop(d,r,"Color"){Some(Variant::Color3uint8(v))=>[v.r,v.g,v.b],Some(Variant::Color3(v))=>[(v.r*255.)as u8,(v.g*255.)as u8,(v.b*255.)as u8],_=>[156,162,151]};
  let m=c.orientation;let rows=[arr(m.x),arr(m.y),arr(m.z)];
  let mut vs=[[0.;3];8];for j in 0..8{let v=[if j&1==0{-s.x/2.}else{s.x/2.},if j&2==0{-s.y/2.}else{s.y/2.},if j&4==0{-s.z/2.}else{s.z/2.}];let q=project(plus(arr(c.position),[dot(rows[0],v),dot(rows[1],v),dot(rows[2],v)]));vs[j]=q;for k in 0..2{lo[k]=lo[k].min(q[k]);hi[k]=hi[k].max(q[k]);}}
  let sides=[([0,2,6,4],0.68),([1,5,7,3],0.87),([0,4,5,1],0.48),([2,3,7,6],1.12),([0,1,3,2],0.76),([4,6,7,5],0.94)];
  for (ids,shade) in sides{let v:Vec<V>=ids.iter().map(|j|vs[*j]).collect();let cross=(v[1][0]-v[0][0])*(v[2][1]-v[0][1])-(v[1][1]-v[0][1])*(v[2][0]-v[0][0]);if cross>=0.{continue;}let z=v.iter().map(|p|p[2]).sum::<f32>()/4.;faces.push((z,v,col.map(|x|((x as f32*shade).clamp(0.,255.))as u8)));}
  parts+=1;if i.class.as_str()=="MeshPart"{proxies+=1;}
 }
 ensure!(parts>0,"no previewable geometry");let scale=((w as f32-50.)/(hi[0]-lo[0]).max(1.)).min((h as f32-50.)/(hi[1]-lo[1]).max(1.));let ox=w as f32/2.-(hi[0]+lo[0])*scale/2.;let oy=h as f32/2.-(hi[1]+lo[1])*scale/2.;faces.sort_by(|a,b|a.0.total_cmp(&b.0));
 let mut svg=format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" viewBox=\"0 0 {w} {h}\"><rect width=\"100%\" height=\"100%\" fill=\"#dbe8df\"/>");
 for (_,vs,c) in faces{write!(svg,"<polygon fill=\"#{:02x}{:02x}{:02x}\" points=\"",c[0],c[1],c[2])?;for v in vs{write!(svg,"{:.2},{:.2} ",v[0]*scale+ox,v[1]*scale+oy)?;}svg.push_str("\"/>");}
 svg.push_str("</svg>");fs::write(out,svg)?;println!("Preview {} | {} primitives | {} mesh bounding boxes | no runtime terrain/textures",out.display(),parts,proxies);Ok(())
}
