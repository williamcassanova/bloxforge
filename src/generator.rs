use super::*;
type V=[f32;3];
type UV=[f32;2];
const COLORS:[[u8;3];16]=[[222,203,160],[120,76,43],[168,89,53],[128,132,113],[75,120,68],[104,156,173],[199,162,105],[74,101,54],[100,147,69],[165,186,91],[221,137,137],[190,63,42],[223,150,59],[238,222,173],[108,79,55],[88,102,113]];
fn add(a:V,b:V)->V{std::array::from_fn(|i|a[i]+b[i])}
fn sub(a:V,b:V)->V{std::array::from_fn(|i|a[i]-b[i])}
fn mul(a:V,b:f32)->V{a.map(|x|x*b)}
fn dot(a:V,b:V)->f32{(0..3).map(|i|a[i]*b[i]).sum()}
fn cross(a:V,b:V)->V{[a[1]*b[2]-a[2]*b[1],a[2]*b[0]-a[0]*b[2],a[0]*b[1]-a[1]*b[0]]}
fn norm(a:V)->V{mul(a,1./dot(a,a).sqrt().max(1e-8))}
struct Rng(u32);
impl Rng{fn next(&mut self)->f32{self.0=self.0.wrapping_mul(1664525).wrapping_add(1013904223);(self.0>>8)as f32/16777216.}fn range(&mut self,a:f32,b:f32)->f32{a+(b-a)*self.next()}}
struct Mesh{p:Vec<V>,n:Vec<V>,uv:Vec<UV>}
impl Mesh{
 fn new()->Self{Self{p:vec![],n:vec![],uv:vec![]}}
 fn tri(&mut self,p:[V;3],uv:[UV;3],m:usize){
  let n=norm(cross(sub(p[1],p[0]),sub(p[2],p[0])));
  if dot(n,n)<0.5{return}
  self.p.extend(p);self.n.extend([n;3]);
  let col=(m%4)as f32;let row=(m/4)as f32;
  self.uv.extend(uv.map(|q|[(col+0.035+q[0].clamp(0.,1.)*0.93)/4.,(row+0.035+q[1].clamp(0.,1.)*0.93)/4.]));
 }
 fn quad(&mut self,p:[V;4],m:usize){self.tri([p[0],p[1],p[2]],[[0.,0.],[1.,0.],[1.,1.]],m);self.tri([p[0],p[2],p[3]],[[0.,0.],[1.,1.],[0.,1.]],m)}
 fn cuboid(&mut self,c:V,s:V,m:usize){self.rotbox(c,s,0.,m)}
 fn rotbox(&mut self,c:V,s:V,ang:f32,m:usize){
  let (a,b)=ang.sin_cos();let mut v=[[0.;3];8];
  for i in 0..8{let x=s[0]*if i&1==0{-0.5}else{0.5};let y=s[1]*if i&2==0{-0.5}else{0.5};let z=s[2]*if i&4==0{-0.5}else{0.5};v[i]=add(c,[x,b*y-a*z,a*y+b*z]);}
  for ids in [[0,4,6,2],[1,3,7,5],[0,1,5,4],[2,6,7,3],[0,2,3,1],[4,5,7,6]]{self.quad(ids.map(|i|v[i]),m);}
 }
 fn beam(&mut self,a:V,b:V,r:f32,m:usize){self.taper(a,b,r,r,m,8)}
 fn taper(&mut self,a:V,b:V,r0:f32,r1:f32,m:usize,n:usize){
  let axis=norm(sub(b,a));if dot(axis,axis)<0.5{return}
  let u=norm(cross(axis,if axis[1].abs()>0.9{[1.,0.,0.]}else{[0.,1.,0.]}));let v=cross(axis,u);
  let pt=|c:V,r:f32,i:usize|{let t=i as f32*std::f32::consts::TAU/n as f32;add(c,mul(add(mul(u,t.cos()),mul(v,t.sin())),r))};
  for i in 0..n{let j=(i+1)%n;let p=pt(a,r0,i);let q=pt(a,r0,j);let s=pt(b,r1,j);let t=pt(b,r1,i);self.quad([p,q,s,t],m);self.tri([a,q,p],[[0.5,0.5],[0.,0.],[1.,0.]],m);self.tri([b,t,s],[[0.5,0.5],[0.,0.],[1.,0.]],m);}
 }
 fn ellipsoid(&mut self,c:V,r:V,m:usize,n:usize,rings:usize){
  let pt=|i:usize,j:usize|{let a=i as f32*std::f32::consts::TAU/n as f32;let b=j as f32*std::f32::consts::PI/rings as f32;add(c,[r[0]*b.sin()*a.cos(),r[1]*b.cos(),r[2]*b.sin()*a.sin()])};
  for j in 0..rings{for i in 0..n{let k=(i+1)%n;self.quad([pt(i,j),pt(k,j),pt(k,j+1),pt(i,j+1)],m);}}
 }
 fn leaf(&mut self,a:V,b:V,w:f32,m:usize){
  let d=norm(sub(b,a));let side=norm(cross(d,[0.,1.,0.]));let side=if dot(side,side)<0.5{[1.,0.,0.]}else{side};let mid=mul(add(a,b),0.5);
  let l=add(mid,mul(side,w));let r=sub(mid,mul(side,w));let ridge=add(mid,[0.,w*0.22,0.]);
  self.tri([a,l,ridge],[[0.5,1.],[0.,0.5],[0.5,0.5]],m);self.tri([l,b,ridge],[[0.,0.5],[0.5,0.],[0.5,0.5]],m);self.tri([b,r,ridge],[[0.5,0.],[1.,0.5],[0.5,0.5]],m);self.tri([r,a,ridge],[[1.,0.5],[0.5,1.],[0.5,0.5]],m);
 }
}
fn window(g:&mut Mesh,x:f32,y:f32,z:f32){
 g.cuboid([x,y,z],[1.03,1.10,0.15],1);g.cuboid([x,y,z+0.087],[0.80,0.87,0.04],5);
 for dx in [-0.45,0.,0.45]{g.cuboid([x+dx,y,z+0.12],[0.08,1.0,0.07],6);}
 for dy in [-0.47,0.,0.47]{g.cuboid([x,y+dy,z+0.12],[0.97,0.08,0.07],6);}
 for side in [-1.,1.]{let q=x+side*0.72;g.cuboid([q,y,z+0.04],[0.4,1.05,0.12],4);for k in 0..8{g.cuboid([q,y-0.45+k as f32*0.12,z+0.12],[0.37,0.06,0.055],8);}}
 g.cuboid([x,y-0.62,z+0.16],[1.18,0.13,0.39],1);
}
fn cottage(g:&mut Mesh,r:&mut Rng,shop:bool){
 g.cuboid([0.,0.18,0.],[6.3,0.36,4.5],3);
 for side in [-1.,1.]{for i in 0..13{g.cuboid([-3.+i as f32*0.5,0.22,side*2.26],[0.46,0.24,0.14],3);}}
 g.cuboid([0.,1.78,0.],[6.,2.95,4.2],0);
 for x in [-3.,3.]{for z in [-2.1,2.1]{g.cuboid([x,1.78,z],[0.20,2.95,0.20],1);}}
 for z in [-2.13,2.13]{for y in [0.42,1.07,3.15]{g.cuboid([0.,y,z],[6.18,0.14,0.13],1);}}
 for x in [-3.03,3.03]{for y in [0.42,3.15]{g.cuboid([x,y,0.],[0.13,0.16,4.25],1);}}
 for x in [-2.2,2.2]{g.cuboid([x,2.1,2.16],[0.12,2.0,0.13],1);}
 // Roof ridge follows X, slopes along Z; individual irregular tiles.
 for x in [-3.,3.]{g.tri([[x,3.2,-2.1],[x,3.2,2.1],[x,4.85,0.]],[[0.,1.],[1.,1.],[0.5,0.]],0);g.beam([x,3.23,-2.18],[x,4.83,0.],0.09,1);g.beam([x,4.83,0.],[x,3.23,2.18],0.09,1);g.cuboid([x,3.9,0.],[0.13,1.45,0.14],1);}
 let angle=(1.65f32/2.45).atan();let slope=(2.45f32.powi(2)+1.65f32.powi(2)).sqrt();
 for side in [-1.,1.]{
  g.rotbox([0.,4.02,side*1.225],[6.7,0.17,slope],side*angle,1);
  for row in 0..9{let z=(row as f32+0.5)*2.45/9.;let y=4.86-z*1.65/2.45;
   for col in 0..15{let x=-3.25+(col as f32+0.5)*6.5/15.+if row%2==0{0.04}else{-0.04};
    g.rotbox([x,y+0.13+r.range(-0.018,0.018),side*z],[0.46,0.11,0.39],side*angle,if shop{4}else{2});
   }
  }
  g.cuboid([0.,3.19,side*2.48],[6.85,0.20,0.17],1);
 }
 for i in 0..18{let x=-3.3+i as f32*0.39;g.beam([x,5.02,0.],[x+0.40,5.02,0.],0.15,if shop{4}else{2});}
 g.cuboid([1.85,4.57,-0.84],[0.62,1.35,0.64],3);for y in [4.2,4.52,4.84,5.14]{g.cuboid([1.85,y,-0.84],[0.66,0.04,0.68],14);}g.cuboid([1.85,5.26,-0.84],[0.84,0.16,0.84],3);
 // Arched plank door with surround, decorative hardware, front windows.
 g.cuboid([0.,1.23,2.19],[1.19,1.73,0.19],14);
 for i in 0..12{let a=i as f32*std::f32::consts::PI/12.;let b=(i+1)as f32*std::f32::consts::PI/12.;g.tri([[0.,2.08,2.31],[0.60*a.cos(),2.08+0.60*a.sin(),2.31],[0.60*b.cos(),2.08+0.60*b.sin(),2.31]],[[0.5,1.],[0.,0.],[1.,0.]],14);g.beam([0.64*a.cos(),2.08+0.64*a.sin(),2.32],[0.64*b.cos(),2.08+0.64*b.sin(),2.32],0.085,1);}
 for x in [-0.64,0.64]{g.cuboid([x,1.24,2.32],[0.15,1.85,0.16],1);}
 for i in 0..6{g.cuboid([-0.49+i as f32*0.195,1.22,2.31],[0.025,1.68,0.03],1);}
 for y in [0.68,1.62]{g.cuboid([0.,y,2.35],[1.10,0.13,0.065],6);}
 g.ellipsoid([0.37,1.18,2.41],[0.09,0.09,0.07],12,8,5);
 for x in [-1.85,1.85]{window(g,x,1.97,2.15);g.cuboid([x,1.21,2.42],[1.02,0.28,0.43],1);
  for i in 0..7{let dx=-0.44+i as f32*0.147;let y=r.range(1.48,1.66);g.ellipsoid([x+dx,y,2.45],[0.11,0.16,0.11],8,7,4);g.ellipsoid([x+dx,y+0.13,2.45],[0.10,0.075,0.10],if i%2==0{10}else{13},7,4);}
 }
 for side in [-1.,1.]{let start=g.p.len();window(g,0.,1.98,3.03);for p in &mut g.p[start..]{*p=[side*p[2],p[1],-side*p[0]];}for n in &mut g.n[start..]{*n=[side*n[2],n[1],-side*n[0]];}}
 g.cuboid([0.,0.21,2.57],[1.7,0.22,0.75],3);
 // Covered porch or market awning.
 let width=if shop{5.3}else{1.9};
 for x in [-width/2.,width/2.]{g.cuboid([x,1.5,3.45],[0.15,2.6,0.15],1);}
 g.rotbox([0.,2.83,2.94],[width+0.25,0.13,1.55],0.22,if shop{13}else{2});
 for i in 0..(if shop{13}else{6}){let n=if shop{13.}else{6.};let x=-width/2.+(i as f32+0.5)*width/n;g.rotbox([x,2.96,2.94],[width/n+0.015,0.06,1.58],0.22,if shop&&i%2==0{4}else if shop{13}else{2});}
 if shop{g.cuboid([0.,3.03,2.27],[2.3,0.43,0.14],1);g.cuboid([0.,3.03,2.36],[2.05,0.32,0.05],6);for x in [-2.2,2.2]{g.cuboid([x,0.45,3.1],[0.7,0.62,0.65],6);for i in 0..5{g.ellipsoid([x+r.range(-0.22,0.22),0.82,r.range(2.9,3.3)],[0.12;3],if i%2==0{11}else{8},8,5);}}}
}
fn tree(g:&mut Mesh,r:&mut Rng,pine:bool){
 let h=if pine{5.8}else{4.2};
 g.taper([0.,0.,0.],[0.1,h*0.77,0.],0.30,0.12,1,11);
 for i in 0..5{let a=i as f32*std::f32::consts::TAU/5.;g.taper([0.,0.36,0.],[a.cos()*0.65,0.035,a.sin()*0.65],0.17,0.055,1,7);}
 if pine{for i in 0..6{let y=1.6+i as f32*0.66;let rad=1.55-i as f32*0.22;g.taper([0.,y,0.],[0.04,y+1.8,0.],rad,0.025,if i%2==0{7}else{8},13);}}
 else{
  for i in 0..7{let a=i as f32*std::f32::consts::TAU/7.+r.range(-0.2,0.2);let y=r.range(2.2,3.35);let p=[a.cos()*r.range(0.85,1.35),y+0.6,a.sin()*r.range(0.85,1.35)];g.taper([0.03,y-0.85,0.],p,0.13,0.035,1,7);
   g.ellipsoid(p,[r.range(0.85,1.23),r.range(0.65,0.92),r.range(0.8,1.1)],if i%2==0{7}else{8},12,7);
   for _ in 0..4{let q=add(p,[r.range(-0.65,0.65),r.range(-0.25,0.5),r.range(-0.65,0.65)]);g.ellipsoid(q,[0.48,0.42,0.48],if r.next()>0.6{9}else{8},9,5);}
  }g.ellipsoid([0.04,4.25,0.],[1.15,0.9,1.12],8,13,8);
 }
}
fn crop(g:&mut Mesh,r:&mut Rng,kind:&str){
 let tall=if kind=="tomato"{1.05}else if kind=="corn"{1.8}else{0.45};
 if kind=="carrot"{g.taper([0.,0.,0.],[0.,0.16,0.],0.02,0.13,12,12);g.ellipsoid([0.,0.16,0.],[0.14,0.15,0.14],12,12,8);}
 if kind=="turnip"{g.ellipsoid([0.,0.18,0.],[0.26,0.21,0.26],13,14,8);g.ellipsoid([0.,0.29,0.],[0.25,0.10,0.25],10,14,6);}
 if kind=="cabbage"{for i in 0..12{let a=i as f32*2.39996;let rad=if i<7{0.27}else{0.13};g.ellipsoid([a.cos()*rad,0.15+if i<7{0.05}else{0.16},a.sin()*rad],[0.25,0.14,0.21],if i%3==0{9}else{8},10,6);}return;}
 g.taper([0.,0.1,0.],[0.,tall,0.],0.036,0.022,4,8);
 let count=if kind=="corn"{8}else{7};
 for i in 0..count{let a=i as f32*2.39996;let y=if kind=="tomato"||kind=="corn"{0.20+i as f32*(tall-0.22)/count as f32}else{0.24};
  let len=if kind=="corn"{0.65}else{r.range(0.3,0.5)};let end=[a.cos()*len,y+if tall>1.2{0.25}else{0.19},a.sin()*len];g.leaf([0.,y,0.],end,if kind=="corn"{0.105}else{0.12},if i%2==0{8}else{4});
  if kind=="tomato"&&i%2==0{let p=[a.cos()*0.28,y-0.06,a.sin()*0.28];g.beam([0.,y,0.],p,0.018,4);g.ellipsoid(p,[0.13,0.12,0.13],11,12,7);}
 }
 if kind=="corn"{for side in [-1.,1.]{g.ellipsoid([side*0.15,1.05,0.],[0.105,0.28,0.10],12,10,8);g.leaf([0.,0.85,0.],[side*0.26,1.36,0.],0.12,8);}}
}
fn prop_model(g:&mut Mesh,kind:&str){
 match kind{
 "fence"=>{for x in [-1.5,1.5]{g.cuboid([x,0.7,0.],[0.22,1.4,0.22],1);g.ellipsoid([x,1.43,0.],[0.17,0.10,0.17],6,8,4);}for y in [0.45,1.05]{g.cuboid([0.,y,0.],[3.,0.17,0.13],6);}},
 "crate"=>{g.cuboid([0.,0.08,0.],[1.,0.16,0.85],14);for side in [-1.,1.]{for i in 0..4{g.cuboid([0.,0.19+i as f32*0.20,side*0.41],[1.,0.17,0.08],6);g.cuboid([side*0.46,0.19+i as f32*0.20,0.],[0.08,0.17,0.85],6);}for x in [-0.44,0.44]{g.cuboid([x,0.48,side*0.45],[0.12,0.91,0.09],1);}g.beam([-0.44,0.08,side*0.48],[0.44,0.86,side*0.48],0.055,1);}},
 "barrel"=>{for i in 0..12{let y=i as f32/12.;let radius=0.36+0.095*(std::f32::consts::PI*y).sin();let next=0.36+0.095*(std::f32::consts::PI*(y+1./12.)).sin();g.taper([0.,y,0.],[0.,y+1./12.,0.],radius,next,6,16);}for y in [0.15,0.85]{g.taper([0.,y,0.],[0.,y+0.085,0.],0.435,0.435,15,16);}},
 "bench"=>{for x in [-0.74,0.74]{for z in [-0.28,0.28]{g.cuboid([x,0.32,z],[0.16,0.64,0.16],1);}g.cuboid([x,0.8,-0.33],[0.14,1.2,0.14],1);}for z in [-0.25,0.,0.25]{g.cuboid([0.,0.68,z],[1.9,0.13,0.22],6);}for y in [0.98,1.23]{g.cuboid([0.,y,-0.38],[1.9,0.20,0.12],6);}},
 _=>{}
 }
}
fn atlas(seed:u32)->Result<Vec<u8>>{
 let n=512usize;let tile=n/4;let mut pixels=vec![0u8;n*n*3];let mut r=Rng(seed^0x91812);
 for y in 0..n{for x in 0..n{let m=y/tile*4+x/tile;let u=(x%tile)as f32/tile as f32;let v=(y%tile)as f32/tile as f32;
  let noise=r.range(-3.,3.);let cloudy=(u*19.+(v*12.).sin()).sin()*3.+(v*31.+u*5.).cos()*2.;
  let grain=match m{1|6|14=> (u*75.+(v*5.).sin()*2.).sin()*5.+(u*17.).sin()*3.,2|3=> (v*10.).sin()*2.+(u*13.).cos()*2.,4|7|8|9=> (u*40.+v*29.).sin()*2.,_=>0.};
  let border=(u.min(1.-u).min(v.min(1.-v))*40.).clamp(0.,1.);let shade=noise+cloudy+grain-8.*(1.-border);
  for k in 0..3{pixels[(y*n+x)*3+k]=(COLORS[m][k]as f32+shade).clamp(0.,255.)as u8;}
 }}
 let mut bytes=Vec::new();{let mut enc=png::Encoder::new(&mut bytes,n as u32,n as u32);enc.set_color(png::ColorType::Rgb);enc.set_depth(png::BitDepth::Eight);enc.write_header()?.write_image_data(&pixels)?;}Ok(bytes)
}
fn export(g:&Mesh,out:&Path,seed:u32,kind:&str)->Result<()>{
 ensure!(!g.p.is_empty()&&g.p.len()%3==0,"empty mesh");ensure!(!out.exists(),"output exists");ensure!(out.extension().and_then(|x|x.to_str())==Some("glb"),"output must be .glb");
 if let Some(p)=out.parent(){if !p.as_os_str().is_empty(){fs::create_dir_all(p)?;}}
 let mut data=Vec::new();let mut views=Vec::new();
 fn push(data:&mut Vec<u8>,views:&mut Vec<Value>,bytes:&[u8],target:Option<u32>){while data.len()%4!=0{data.push(0);}let mut v=json!({"buffer":0,"byteOffset":data.len(),"byteLength":bytes.len()});if let Some(t)=target{v["target"]=json!(t);}views.push(v);data.extend(bytes);}
 for bytes in [g.p.iter().flatten().flat_map(|f|f.to_le_bytes()).collect::<Vec<_>>(),g.n.iter().flatten().flat_map(|f|f.to_le_bytes()).collect(),g.uv.iter().flatten().flat_map(|f|f.to_le_bytes()).collect()]{push(&mut data,&mut views,&bytes,Some(34962));}
 push(&mut data,&mut views,&atlas(seed)?,None);
 let mut lo=[f32::INFINITY;3];let mut hi=[f32::NEG_INFINITY;3];for p in &g.p{for i in 0..3{lo[i]=lo[i].min(p[i]);hi[i]=hi[i].max(p[i]);}}
 let j=json!({"asset":{"version":"2.0","generator":"BLOXFORGE Rust 0.8"},"scene":0,"scenes":[{"nodes":[0]}],"nodes":[{"mesh":0,"name":kind}],"meshes":[{"name":kind,"primitives":[{"attributes":{"POSITION":0,"NORMAL":1,"TEXCOORD_0":2},"material":0,"mode":4}]}],"accessors":[{"bufferView":0,"componentType":5126,"count":g.p.len(),"type":"VEC3","min":lo,"max":hi},{"bufferView":1,"componentType":5126,"count":g.p.len(),"type":"VEC3"},{"bufferView":2,"componentType":5126,"count":g.p.len(),"type":"VEC2"}],"bufferViews":views,"buffers":[{"byteLength":data.len()}],"images":[{"bufferView":3,"mimeType":"image/png"}],"textures":[{"source":0}],"materials":[{"name":"Painted procedural atlas","doubleSided":true,"pbrMetallicRoughness":{"baseColorTexture":{"index":0},"metallicFactor":0.0,"roughnessFactor":0.88}}]});
 let mut j=serde_json::to_vec(&j)?;while j.len()%4!=0{j.push(b' ');}while data.len()%4!=0{data.push(0);}
 let mut f=BufWriter::new(fs::File::create(out)?);f.write_all(b"glTF")?;f.write_all(&2u32.to_le_bytes())?;f.write_all(&((28+j.len()+data.len())as u32).to_le_bytes())?;f.write_all(&(j.len()as u32).to_le_bytes())?;f.write_all(b"JSON")?;f.write_all(&j)?;f.write_all(&(data.len()as u32).to_le_bytes())?;f.write_all(b"BIN\0")?;f.write_all(&data)?;f.flush()?;
 println!("{}",json!({"file":out,"kind":kind,"seed":seed,"triangles":g.p.len()/3,"bounds":{"min":lo,"max":hi},"texture":"512x512 procedural atlas","uploaded":false}));Ok(())
}
const KINDS:[&str;13]=["cottage","shop","oak","pine","carrot","turnip","tomato","corn","cabbage","fence","crate","barrel","bench"];
pub fn run(a:&[String])->Result<()>{
 let action=arg(a,1)?;
 if action=="list"{println!("{}",json!(KINDS));return Ok(())}
 let seed=opt(a,"--seed","42").parse::<u32>()?;
 let make=|kind:&str,out:&Path|->Result<()>{
  ensure!(KINDS.contains(&kind),"unknown asset type; use asset list");
  let mut g=Mesh::new();let mut r=Rng(seed);
  match kind{"cottage"|"shop"=>cottage(&mut g,&mut r,kind=="shop"),"oak"|"pine"=>tree(&mut g,&mut r,kind=="pine"),"carrot"|"turnip"|"tomato"|"corn"|"cabbage"=>crop(&mut g,&mut r,kind),_=>prop_model(&mut g,kind)}
  export(&g,out,seed,kind)
 };
 match action{
 "generate"=>make(arg(a,2)?,Path::new(arg(a,3)?)),
 "pack"=>{let dir=Path::new(arg(a,2)?);ensure!(!dir.exists(),"pack directory exists");fs::create_dir_all(dir)?;for k in KINDS{make(k,&dir.join(format!("{k}.glb")))?;}fs::write(dir.join("manifest.json"),serde_json::to_vec_pretty(&json!({"version":1,"seed":seed,"assets":KINDS.iter().map(|k|json!({"kind":k,"file":format!("{k}.glb"),"upload_status":"local_only"})).collect::<Vec<_>>()}))?)?;Ok(())},
 _=>bail!("asset list | asset generate KIND OUT.glb [--seed N] | asset pack DIRECTORY [--seed N]")
 }
}
