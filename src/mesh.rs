use super::*;
use std::io::Cursor;
type V=[f32;3];
type UV=[f32;2];
fn add(a:V,b:V)->V{[a[0]+b[0],a[1]+b[1],a[2]+b[2]]}
fn sub(a:V,b:V)->V{[a[0]-b[0],a[1]-b[1],a[2]-b[2]]}
fn mul(a:V,b:f32)->V{[a[0]*b,a[1]*b,a[2]*b]}
fn dot(a:V,b:V)->f32{a[0]*b[0]+a[1]*b[1]+a[2]*b[2]}
fn cross(a:V,b:V)->V{[a[1]*b[2]-a[2]*b[1],a[2]*b[0]-a[0]*b[2],a[0]*b[1]-a[1]*b[0]]}
fn norm(a:V)->V{mul(a,1./dot(a,a).sqrt().max(1e-8))}
fn u(j:&Value,k:&str)->Result<usize>{j[k].as_u64().and_then(|v|usize::try_from(v).ok()).ok_or_else(||anyhow!("missing/invalid {k}"))}
fn offset(j:&Value,k:&str)->Result<usize>{if j[k].is_null(){Ok(0)}else{u(j,k)}}
fn span(b:&[u8],off:usize,n:usize)->Result<&[u8]>{b.get(off..off.checked_add(n).ok_or_else(||anyhow!("overflow"))?).ok_or_else(||anyhow!("invalid GLB range"))}
fn le(b:&[u8],off:usize)->Result<u32>{Ok(u32::from_le_bytes(span(b,off,4)?.try_into()?))}
fn idx<'a>(j:&'a Value,k:&str,n:usize)->Result<&'a Value>{j[k].as_array().and_then(|a|a.get(n)).ok_or_else(||anyhow!("invalid {k} index {n}"))}
fn arr(j:&Value,k:&str)->Vec<Value>{j[k].as_array().cloned().unwrap_or_default()}
fn view<'a>(j:&Value,b:&'a[u8],n:usize)->Result<(&'a[u8],usize)>{
 let v=idx(j,"bufferViews",n)?;ensure!(u(v,"buffer")?==0,"external buffer unsupported");
 let a=offset(v,"byteOffset")?;let len=u(v,"byteLength")?;
 Ok((span(b,a,len)?,offset(v,"byteStride")?))
}
fn accessor<'a>(j:&Value,b:&'a[u8],n:usize,kind:&str)->Result<(&'a[u8],usize,usize,usize)>{
 let a=idx(j,"accessors",n)?;ensure!(a["type"].as_str()==Some(kind)&&a["sparse"].is_null(),"unsupported accessor");
 let (v,stride)=view(j,b,u(a,"bufferView")?)?;
 let ct=u(a,"componentType")?;let elem=match ct{5121=>1,5123=>2,5125|5126=>4,_=>bail!("unsupported component {ct}")};
 let comps=match kind{"SCALAR"=>1,"VEC2"=>2,"VEC3"=>3,_=>bail!("unsupported accessor shape")};let width=elem*comps;
 let stride=if stride==0{width}else{stride};ensure!(stride>=width,"invalid stride");
 let n=u(a,"count")?;ensure!(n<=2_000_000,"accessor too large");let start=offset(a,"byteOffset")?;
 let total=if n==0{0}else{(n-1).checked_mul(stride).and_then(|v|v.checked_add(width)).ok_or_else(||anyhow!("accessor overflow"))?};
 Ok((span(v,start,total)?,stride,n,ct))
}
fn floats<const N:usize>(j:&Value,b:&[u8],n:usize,kind:&str)->Result<Vec<[f32;N]>>{
 let (buf,stride,count,ct)=accessor(j,b,n,kind)?;ensure!(ct==5126,"only float attributes supported");
 let mut out=Vec::with_capacity(count);
 for i in 0..count{let mut v=[0.;N];for k in 0..N{v[k]=f32::from_bits(le(buf,i*stride+k*4)?);ensure!(v[k].is_finite(),"nonfinite attribute");}out.push(v);}Ok(out)
}
fn indices(j:&Value,b:&[u8],n:usize)->Result<Vec<usize>>{
 let (buf,s,count,ct)=accessor(j,b,n,"SCALAR")?;
 (0..count).map(|i|Ok(match ct{5121=>buf[i*s]as usize,5123=>u16::from_le_bytes(span(buf,i*s,2)?.try_into()?)as usize,5125=>le(buf,i*s)?as usize,_=>bail!("unsupported indices")})).collect()
}
#[derive(Clone)]
struct Texture{w:usize,h:usize,rgb:Vec<u8>}
impl Texture{
 fn load(data:&[u8])->Result<Self>{
  let mut decoder=png::Decoder::new(Cursor::new(data));decoder.set_transformations(png::Transformations::EXPAND|png::Transformations::STRIP_16);
  let mut reader=decoder.read_info()?;let info=reader.info();
  ensure!(info.width<=4096&&info.height<=4096&&info.width>0&&info.height>0,"texture dimensions out of range");
  let mut bytes=vec![0;reader.output_buffer_size()];let output=reader.next_frame(&mut bytes)?;let data=&bytes[..output.buffer_size()];
  let channels=match output.color_type{png::ColorType::Rgb=>3,png::ColorType::Rgba=>4,png::ColorType::Grayscale=>1,png::ColorType::GrayscaleAlpha=>2,_=>bail!("unsupported PNG color")};
  let rgb=data.chunks_exact(channels).flat_map(|v|if channels>=3{[v[0],v[1],v[2]]}else{[v[0];3]}).collect();
  Ok(Self{w:output.width as usize,h:output.height as usize,rgb})
 }
 fn sample(&self,uv:UV)->V{
  let x=(uv[0].rem_euclid(1.)*(self.w-1)as f32).clamp(0.,(self.w-1)as f32);let y=(uv[1].rem_euclid(1.)*(self.h-1)as f32).clamp(0.,(self.h-1)as f32);
  let (x0,y0)=(x.floor()as usize,y.floor()as usize);let (x1,y1)=((x0+1).min(self.w-1),(y0+1).min(self.h-1));let (a,b)=(x-x0 as f32,y-y0 as f32);
  let px=|x:usize,y:usize,k:usize|self.rgb[(y*self.w+x)*3+k]as f32/255.;
  std::array::from_fn(|k| (px(x0,y0,k)*(1.-a)+px(x1,y0,k)*a)*(1.-b)+(px(x0,y1,k)*(1.-a)+px(x1,y1,k)*a)*b)
 }
}
#[derive(Clone)]
struct Mat{tex:Option<usize>,color:V,rough:f32,metal:f32,mr:Option<usize>,normal:Option<usize>,normal_scale:f32,ao:Option<usize>,ao_strength:f32,emissive:Option<usize>,emission:V}
impl Default for Mat{fn default()->Self{Self{tex:None,color:[0.75;3],rough:1.,metal:0.,mr:None,normal:None,normal_scale:1.,ao:None,ao_strength:1.,emissive:None,emission:[0.;3]}}}
#[derive(Clone,Copy)]
struct Vertex{p:V,n:V,uv:UV}
#[derive(Clone)]
struct Tri{v:[Vertex;3],mat:usize}
#[derive(Default)]
struct Scene{tris:Vec<Tri>,textures:Vec<Texture>,mats:Vec<Mat>,vertices:usize}
fn scalar(v:&Value,default:f32)->Result<f32>{if v.is_null(){return Ok(default)}let f=v.as_f64().ok_or_else(||anyhow!("expected number"))?as f32;ensure!(f.is_finite(),"nonfinite number");Ok(f)}
fn vec_json(v:&Value,default:V)->Result<V>{
 if v.is_null(){return Ok(default)}let a=v.as_array().ok_or_else(||anyhow!("expected vector"))?;ensure!(a.len()>=3,"expected 3 numbers");Ok([scalar(&a[0],0.)?,scalar(&a[1],0.)?,scalar(&a[2],0.)?])
}
fn glb(path:&Path)->Result<Scene>{
 ensure!(fs::metadata(path)?.len()<=128*1024*1024,"GLB too large");
 let b=fs::read(path)?;ensure!(span(&b,0,4)?==b"glTF"&&le(&b,4)?==2&&le(&b,8)?as usize==b.len(),"invalid GLB header");
 let n=le(&b,12)?as usize;ensure!(span(&b,16,4)?==b"JSON","missing JSON chunk");let j:Value=serde_json::from_slice(span(&b,20,n)?)?;
 let o=20+n;let len=le(&b,o)?as usize;ensure!(span(&b,o+4,4)?==b"BIN\0","missing binary chunk");let bin=span(&b,o+8,len)?;
 ensure!(j["extensionsRequired"].as_array().map(|a|a.is_empty()).unwrap_or(true),"required glTF extensions unsupported");
 // Version 0.3 supports static, already-baked mesh nodes only. Reject other transforms rather than silently misrender.
 let nodes=arr(&j,"nodes");
 for node in &nodes{
  ensure!(["matrix","translation","rotation","scale","skin"].iter().all(|k|node[*k].is_null()),"node transforms/skinning not supported; bake transforms in Blender");
  ensure!(node["children"].as_array().map(|x|x.is_empty()).unwrap_or(true),"nested nodes unsupported; flatten model before export");
 }
 ensure!(j["animations"].as_array().map(|x|x.is_empty()).unwrap_or(true),"animated GLB unsupported");
 let mut s=Scene::default();
 for im in arr(&j,"images"){
  ensure!(im["mimeType"].as_str()==Some("image/png"),"only embedded PNG textures supported");
  let (data,_)=view(&j,bin,u(&im,"bufferView")?)?;s.textures.push(Texture::load(data)?);
 }
 for mat in arr(&j,"materials"){
  let p=&mat["pbrMetallicRoughness"];
  let texture=|v:&Value|->Result<Option<usize>>{if v.is_null(){return Ok(None)} ensure!(v["texCoord"].as_u64().unwrap_or(0)==0,"only TEXCOORD_0 supported");ensure!(v["extensions"].is_null(),"texture transforms unsupported");let a=idx(&j,"textures",u(v,"index")?)?;let k=u(a,"source")?;ensure!(k<s.textures.len(),"bad texture");Ok(Some(k))};
  ensure!(mat["alphaMode"].as_str().unwrap_or("OPAQUE")=="OPAQUE","alpha materials not supported");
  ensure!(mat["extensions"].is_null(),"material extensions unsupported");
  s.mats.push(Mat{tex:texture(&p["baseColorTexture"])?,color:vec_json(&p["baseColorFactor"],[1.;3])?,rough:scalar(&p["roughnessFactor"],1.)?.clamp(0.04,1.),metal:scalar(&p["metallicFactor"],1.)?.clamp(0.,1.),mr:texture(&p["metallicRoughnessTexture"])?,normal:texture(&mat["normalTexture"])?,normal_scale:scalar(&mat["normalTexture"]["scale"],1.)?,ao:texture(&mat["occlusionTexture"])?,ao_strength:scalar(&mat["occlusionTexture"]["strength"],1.)?.clamp(0.,1.),emissive:texture(&mat["emissiveTexture"])?,emission:vec_json(&mat["emissiveFactor"],[0.;3])?});
 }
 let default=s.mats.len();s.mats.push(Mat::default());
 let mut mesh_ids=Vec::new();
 if nodes.is_empty(){mesh_ids.extend(0..arr(&j,"meshes").len());}
 else{let scenes=arr(&j,"scenes");let roots=if scenes.is_empty(){(0..nodes.len()).collect::<Vec<_>>()}else{
  let scene=scenes.get(j["scene"].as_u64().unwrap_or(0)as usize).ok_or_else(||anyhow!("bad scene"))?;
  scene["nodes"].as_array().ok_or_else(||anyhow!("no root nodes"))?.iter().map(|v|v.as_u64().map(|x|x as usize).ok_or_else(||anyhow!("bad node"))).collect::<Result<Vec<_>>>()?};
  for i in roots{let n=nodes.get(i).ok_or_else(||anyhow!("bad node"))?;if !n["mesh"].is_null(){mesh_ids.push(u(n,"mesh")?);}}
 }
 for i in mesh_ids{
  let mesh=idx(&j,"meshes",i)?;
  for prim in arr(mesh,"primitives"){
   ensure!(prim["mode"].as_u64().unwrap_or(4)==4,"only triangles supported");
   let a=&prim["attributes"];let pos=floats::<3>(&j,bin,u(a,"POSITION")?,"VEC3")?;
   let normals=if a["NORMAL"].is_null(){None}else{Some(floats::<3>(&j,bin,u(a,"NORMAL")?,"VEC3")?)};
   let uv=if a["TEXCOORD_0"].is_null(){None}else{Some(floats::<2>(&j,bin,u(a,"TEXCOORD_0")?,"VEC2")?)};
   ensure!(normals.as_ref().map(|x|x.len()==pos.len()).unwrap_or(true)&&uv.as_ref().map(|x|x.len()==pos.len()).unwrap_or(true),"attribute size mismatch");
   let inds=if prim["indices"].is_null(){(0..pos.len()).collect()}else{indices(&j,bin,u(&prim,"indices")?)?};
   ensure!(inds.len()%3==0&&s.tris.len()+inds.len()/3<=500_000,"triangle budget exceeded");
   let m=if prim["material"].is_null(){default}else{u(&prim,"material")?};ensure!(m<s.mats.len(),"invalid material");
   ensure!([s.mats[m].tex,s.mats[m].mr,s.mats[m].normal,s.mats[m].ao,s.mats[m].emissive].iter().all(|x|x.is_none())||uv.is_some(),"textured mesh missing UVs");
   s.vertices+=pos.len();
   for t in inds.chunks_exact(3){ensure!(t.iter().all(|i|*i<pos.len()),"index out of bounds");
    let n=norm(cross(sub(pos[t[1]],pos[t[0]]),sub(pos[t[2]],pos[t[0]])));
    let v=std::array::from_fn(|k|{let i=t[k];Vertex{p:pos[i],n:norm(normals.as_ref().map(|x|x[i]).unwrap_or(n)),uv:uv.as_ref().map(|x|x[i]).unwrap_or([0.;2])}});
    s.tris.push(Tri{v,mat:m});
   }
  }
 }
 ensure!(!s.tris.is_empty(),"no mesh triangles");Ok(s)
}
fn bounds(s:&Scene)->(V,V){
 let mut lo=[f32::INFINITY;3];let mut hi=[f32::NEG_INFINITY;3];
 for t in &s.tris{for v in &t.v{for k in 0..3{lo[k]=lo[k].min(v.p[k]);hi[k]=hi[k].max(v.p[k]);}}}(lo,hi)
}
fn info(s:&Scene)->Value{
 let (lo,hi)=bounds(s);json!({"vertices":s.vertices,"triangles":s.tris.len(),"bounds":{"min":lo,"max":hi},"textures":s.textures.iter().map(|t|json!({"width":t.w,"height":t.h})).collect::<Vec<_>>(),"materials":s.mats.len()-1,"pbr_maps":{"metallic_roughness":s.mats.iter().filter(|m|m.mr.is_some()).count(),"normal":s.mats.iter().filter(|m|m.normal.is_some()).count(),"occlusion":s.mats.iter().filter(|m|m.ao.is_some()).count(),"emissive":s.mats.iter().filter(|m|m.emissive.is_some()).count()},"upload_verified":false})
}
fn merge(s:&mut Scene,mut other:Scene,pos:V,scale:f32,yaw:f32,tint:V)->Result<()>{
 ensure!(scale>0.&&scale<=1000.,"scale must be 0..1000");ensure!(s.tris.len()+other.tris.len()<=500_000,"scene triangle budget exceeded");
 let(a,b)=yaw.to_radians().sin_cos();let rot=|v:V|[v[0]*b+v[2]*a,v[1],-v[0]*a+v[2]*b];
 let tx=s.textures.len();let mat=s.mats.len();
 for m in &mut other.mats{for field in [&mut m.tex,&mut m.mr,&mut m.normal,&mut m.ao,&mut m.emissive]{if let Some(i)=*field{*field=Some(i+tx)}}for k in 0..3{m.color[k]*=tint[k];}}
 for t in &mut other.tris{t.mat+=mat;for v in &mut t.v{v.p=add(mul(rot(v.p),scale),pos);v.n=rot(v.n);}}
 s.vertices+=other.vertices;s.textures.extend(other.textures);s.mats.extend(other.mats);s.tris.extend(other.tris);Ok(())
}
#[derive(Clone,Copy)]
struct Camera{right:V,up:V,forward:V,origin:V,scale:f32,w:usize,h:usize}
impl Camera{
 fn project(&self,p:V)->V{let v=sub(p,self.origin);[dot(v,self.right)*self.scale+self.w as f32*0.5,-dot(v,self.up)*self.scale+self.h as f32*0.5,dot(v,self.forward)]}
 fn fit(s:&Scene,dir:V,w:usize,h:usize,pad:f32)->Self{
  let forward=norm(dir);let right=norm(cross([0.,1.,0.],forward));let up=norm(cross(forward,right));let(lo,hi)=bounds(s);let origin=mul(add(lo,hi),0.5);
  let mut x=0f32;let mut y=0f32;
  for t in &s.tris{for v in &t.v{let p=sub(v.p,origin);x=x.max(dot(p,right).abs());y=y.max(dot(p,up).abs());}}
  let scale=(w as f32*pad/(2.*x.max(0.01))).min(h as f32*pad/(2.*y.max(0.01)));
  Self{right,up,forward,origin,scale,w,h}
 }
}
fn edge(a:V,b:V,x:f32,y:f32)->f32{(x-a[0])*(b[1]-a[1])-(y-a[1])*(b[0]-a[0])}
fn raster(t:&Tri,c:&Camera,mut pixel:impl FnMut(usize,usize,[f32;3],f32)){
 let p=t.v.map(|v|c.project(v.p));let a=edge(p[0],p[1],p[2][0],p[2][1]);if a.abs()<1e-7{return;}
 let x0=p.iter().map(|v|v[0]).fold(f32::INFINITY,f32::min).floor().max(0.)as usize;
 let x1=p.iter().map(|v|v[0]).fold(f32::NEG_INFINITY,f32::max).ceil().clamp(0.,c.w as f32)as usize;
 let y0=p.iter().map(|v|v[1]).fold(f32::INFINITY,f32::min).floor().max(0.)as usize;
 let y1=p.iter().map(|v|v[1]).fold(f32::NEG_INFINITY,f32::max).ceil().clamp(0.,c.h as f32)as usize;
 for y in y0..y1{for x in x0..x1{let(xx,yy)=(x as f32+0.5,y as f32+0.5);let b0=edge(p[1],p[2],xx,yy)/a;let b1=edge(p[2],p[0],xx,yy)/a;let b2=1.-b0-b1;if b0>=-1e-5&&b1>=-1e-5&&b2>=-1e-5{pixel(x,y,[b0,b1,b2],b0*p[0][2]+b1*p[1][2]+b2*p[2][2]);}}}
}
fn interp(t:&Tri,b:[f32;3],normal:bool)->V{let mut v=[0.;3];for i in 0..3{v=add(v,mul(if normal{t.v[i].n}else{t.v[i].p},b[i]));}v}
fn linear(c:f32)->f32{let c=c.clamp(0.,1.);if c<=0.04045{c/12.92}else{((c+0.055)/1.055).powf(2.4)}}
fn srgb(c:f32)->f32{let c=c.clamp(0.,1.);if c<=0.0031308{12.92*c}else{1.055*c.powf(1./2.4)-0.055}}
fn tone(c:f32)->f32{let x=c.max(0.);((x*(2.51*x+0.03))/(x*(2.43*x+0.59)+0.14)).clamp(0.,1.)}
fn uv_at(t:&Tri,b:[f32;3])->UV{std::array::from_fn(|k|t.v[0].uv[k]*b[0]+t.v[1].uv[k]*b[1]+t.v[2].uv[k]*b[2])}
fn tangent(t:&Tri)->Option<(V,V)>{
 let e1=sub(t.v[1].p,t.v[0].p);let e2=sub(t.v[2].p,t.v[0].p);
 let a=t.v[1].uv[0]-t.v[0].uv[0];let b=t.v[1].uv[1]-t.v[0].uv[1];let c=t.v[2].uv[0]-t.v[0].uv[0];let d=t.v[2].uv[1]-t.v[0].uv[1];let det=a*d-b*c;
 if det.abs()<1e-8{return None}Some((norm(mul(sub(mul(e1,d),mul(e2,b)),1./det)),norm(mul(sub(mul(e2,a),mul(e1,c)),1./det))))
}
struct Settings{w:usize,h:usize,ss:usize,yaw:f32,elev:f32,sun:V,sun_color:V,sky:V,energy:f32,ambient:f32,exposure:f32,shadow:usize,soft:i32,ao:bool,background:V}
fn render(s:&Scene,out:&Path,o:&Settings)->Result<()>{
 let(w,h)=(o.w*o.ss,o.h*o.ss);
 ensure!((128..=1600).contains(&o.w)&&(128..=1600).contains(&o.h)&&w*h<=4_200_000,"render pixel budget exceeded");
 ensure!(out.extension().and_then(|x|x.to_str())==Some("png"),"output must be PNG");ensure!(!s.tris.is_empty(),"scene empty");
 let(a,b)=o.yaw.to_radians().sin_cos();let(e,f)=o.elev.clamp(5.,80.).to_radians().sin_cos();
 let cam=Camera::fit(s,[a*f,e,b*f],w,h,0.81);
 let light=o.sun;let shadow=Camera::fit(s,light,o.shadow,o.shadow,0.91);let mut sd=vec![f32::NEG_INFINITY;shadow.w*shadow.h];
 for t in &s.tris{raster(t,&shadow,|x,y,_,z|{let i=y*shadow.w+x;sd[i]=sd[i].max(z);});}
 let mut rgb=vec![[0f32;3];w*h];let mut depth=vec![f32::NEG_INFINITY;w*h];let mut normals=vec![[0f32;3];w*h];
 let (lo,hi)=bounds(s);let extent=dot(sub(hi,lo),sub(hi,lo)).sqrt().max(0.01);let ground=lo[1]-0.008*extent;
 let shadow_at=|p:V|->f32{let q=shadow.project(p);let mut blocked=0.;let mut total=0.;for dy in -o.soft..=o.soft{for dx in -o.soft..=o.soft{let x=q[0].floor()as i32+dx;let y=q[1].floor()as i32+dy;if x>=0&&y>=0&&(x as usize)<shadow.w&&(y as usize)<shadow.h{total+=1.;if sd[y as usize*shadow.w+x as usize]>q[2]+extent*0.0018{blocked+=1.;}}}}if total>0.{blocked/total}else{0.}};
 for y in 0..h{for x in 0..w{
  let t=y as f32/h as f32;let origin=add(cam.origin,add(mul(cam.right,(x as f32+0.5-w as f32*0.5)/cam.scale),mul(cam.up,-(y as f32+0.5-h as f32*0.5)/cam.scale)));let d=(ground-origin[1])/cam.forward[1];let p=add(origin,mul(cam.forward,d));let sh=shadow_at(p);
  rgb[y*w+x]=mul(o.background,(1.-0.12*t)*(1.-0.35*sh));
 }}
 let half=norm(add(light,cam.forward));
 for t in &s.tris{
  let m=&s.mats[t.mat];let tangent_frame=if m.normal.is_some(){tangent(t)}else{None};
  raster(t,&cam,|x,y,b,z|{let i=y*w+x;if z<=depth[i]{return;}depth[i]=z;
   let p=interp(t,b,false);let mut n=norm(interp(t,b,true));if dot(n,cam.forward)<0.{n=mul(n,-1.);}
   let uv=uv_at(t,b);
   let sample=|id:Option<usize>|id.map(|id|s.textures[id].sample(uv)).unwrap_or([1.;3]);
   if let (Some(id),Some((t0,b0)))=(m.normal,tangent_frame){let q=sample(Some(id));let tangent=norm(sub(t0,mul(n,dot(t0,n))));let mut bitangent=norm(cross(n,tangent));if dot(bitangent,b0)<0.{bitangent=mul(bitangent,-1.)};n=norm(add(add(mul(tangent,(2.*q[0]-1.)*m.normal_scale),mul(bitangent,(2.*q[1]-1.)*m.normal_scale)),mul(n,2.*q[2]-1.)));}
   normals[i]=n;
   let tex=sample(m.tex);let base:V=std::array::from_fn(|k|linear(tex[k])*m.color[k].clamp(0.,1.));
   let mr=sample(m.mr);let rough=(m.rough*mr[1]).clamp(0.045,1.);let metal=(m.metal*mr[2]).clamp(0.,1.);
   let oc=1.-m.ao_strength*(1.-sample(m.ao)[0]);
   let nl=dot(n,light).max(0.);let nv=dot(n,cam.forward).max(0.001);let nh=dot(n,half).max(0.);let vh=dot(cam.forward,half).max(0.);
   let alpha2=rough.powi(4);let den=nh*nh*(alpha2-1.)+1.;let distribution=alpha2/(std::f32::consts::PI*den*den).max(1e-7);
   let k=(rough+1.).powi(2)/8.;let geometry=nv/(nv*(1.-k)+k)*nl/(nl*(1.-k)+k);
   let sh=if nl>0.{shadow_at(add(p,mul(n,extent*0.0008)))}else{1.};
   let hemisphere=0.5+0.5*n[1];let emission=sample(m.emissive);
   for c in 0..3{
    let f0=0.04*(1.-metal)+base[c]*metal;let fresnel=f0+(1.-f0)*(1.-vh).powi(5);
    let spec=distribution*geometry*fresnel/(4.*nv*nl.max(0.001));
    let diffuse=(1.-fresnel)*(1.-metal)*base[c]/std::f32::consts::PI;
    let indirect=base[c]*o.ambient*oc*(0.38+0.62*hemisphere)*o.sky[c]*(1.-0.65*metal)+f0*o.ambient*0.22;
    rgb[i][c]=indirect+(diffuse+spec)*o.sun_color[c]*o.energy*nl*(1.-0.88*sh)+linear(emission[c])*m.emission[c];
   }
  });
 }
 if o.ao{
  let mut occ=vec![1f32;w*h];let radius=(4*o.ss)as i32;
  for y in 0..h{for x in 0..w{let i=y*w+x;if !depth[i].is_finite(){continue;}
   let mut hit=0.;let mut total=0.;
   for (dx,dy) in [(1,0),(-1,0),(0,1),(0,-1),(1,1),(-1,-1),(1,-1),(-1,1)]{for step in [radius,radius*2]{let(xx,yy)=(x as i32+dx*step,y as i32+dy*step);if xx<0||yy<0||xx>=w as i32||yy>=h as i32{continue;}let j=yy as usize*w+xx as usize;if !depth[j].is_finite(){continue;}let dz=depth[j]-depth[i];let range=extent*0.035;if dz>extent*0.001&&dz<range{hit+=(1.-dz/range)*(0.6+0.4*(1.-dot(normals[i],normals[j]).max(0.)));}total+=1.;}}
   if total>0.{occ[i]=1.-0.24*hit/total;}
  }}
  for i in 0..rgb.len(){if depth[i].is_finite(){rgb[i]=mul(rgb[i],occ[i]);}}
 }
 let mut bytes=vec![0u8;o.w*o.h*3];let gain=2f32.powf(o.exposure);
 for y in 0..o.h{for x in 0..o.w{for c in 0..3{let mut sum=0.;for dy in 0..o.ss{for dx in 0..o.ss{sum+=rgb[(y*o.ss+dy)*w+x*o.ss+dx][c];}}bytes[(y*o.w+x)*3+c]=(srgb(tone(sum/(o.ss*o.ss)as f32*gain))*255.+0.5)as u8;}}}
 if let Some(p)=out.parent(){if !p.as_os_str().is_empty(){fs::create_dir_all(p)?;}}
 let mut enc=png::Encoder::new(BufWriter::new(fs::File::create(out)?),o.w as u32,o.h as u32);enc.set_color(png::ColorType::Rgb);enc.set_depth(png::BitDepth::Eight);enc.set_source_srgb(png::SrgbRenderingIntent::Perceptual);let mut writer=enc.write_header()?;writer.write_image_data(&bytes)?;
 println!("Rendered {} | {} triangles | {} textures | {}x{} | GGX + tone mapping | {}x supersampling",out.display(),s.tris.len(),s.textures.len(),o.w,o.h,o.ss);Ok(())
}
fn render_args(s:&Scene,a:&[String],default:&str)->Result<()>{
 let preset=opt(a,"--lighting","day");
 let(sun,sun_color,sky,energy,ambient,background)=match preset{
 "day"=>([-0.65,1.,0.55],[1.,0.93,0.81],[0.78,0.9,1.],2.7,0.65,[0.73,0.82,0.92]),
 "sunset"=>([-0.9,0.32,0.4],[1.,0.51,0.25],[0.64,0.72,1.],3.2,0.48,[0.89,0.59,0.40]),
 "overcast"=>([-0.25,1.,0.2],[0.91,0.95,1.],[0.89,0.95,1.],0.8,1.0,[0.64,0.71,0.78]),
 "studio"=>([-0.65,1.,0.55],[1.,0.96,0.9],[0.92,0.96,1.],2.8,0.55,[0.78,0.76,0.70]),
 _=>bail!("lighting: day|sunset|overcast|studio")};
 let ss=opt(a,"--aa","1").parse::<usize>()?;let shadow=opt(a,"--shadow","768").parse::<usize>()?;let soft=opt(a,"--softness","1").parse::<i32>()?;
 let exposure=num(opt(a,"--exposure","0"))?;
 ensure!((1..=2).contains(&ss)&&(256..=1536).contains(&shadow)&&(0..=3).contains(&soft)&&(-3.0..=3.).contains(&exposure),"render option bounds");
 let o=Settings{w:opt(a,"--width","800").parse()?,h:opt(a,"--height","650").parse()?,ss,yaw:num(opt(a,"--yaw","35"))?,elev:num(opt(a,"--elevation","23"))?,sun:norm(sun),sun_color,sky,energy,ambient,exposure,shadow,soft,ao:!a.iter().any(|x|x=="--no-ao"),background};
 render(s,Path::new(opt(a,"--output",default)),&o)
}
fn scene_read(p:&Path)->Result<Value>{let j:Value=serde_json::from_str(&fs::read_to_string(p)?)?;ensure!(j["version"]==1&&j["objects"].is_array(),"invalid local preview scene");Ok(j)}
fn scene_save(p:&Path,j:&Value)->Result<()>{if let Some(parent)=p.parent(){if !parent.as_os_str().is_empty(){fs::create_dir_all(parent)?;}}let t=p.with_extension(format!("tmp-{}",std::process::id()));fs::write(&t,serde_json::to_vec_pretty(j)?)?;if p.exists(){fs::copy(p,format!("{}.bak",p.display()))?;}fs::rename(t,p)?;Ok(())}
pub fn command(a:&[String])->Result<()>{
 match(arg(a,0)?,arg(a,1)?){
  ("mesh","inspect")=>{let s=glb(Path::new(arg(a,2)?))?;println!("{}",serde_json::to_string_pretty(&info(&s))?);}
  ("mesh","render")=>{let s=glb(Path::new(arg(a,2)?))?;render_args(&s,a,"mesh-preview.png")?;}
  ("mesh","import")=>{let p=Path::new(arg(a,2)?);let s=glb(p)?;let dest=Path::new(arg(a,3)?);ensure!(!dest.exists(),"destination exists");ensure!(dest.extension().and_then(|x|x.to_str())==Some("glb"),"destination must be .glb");if let Some(p)=dest.parent(){if !p.as_os_str().is_empty(){fs::create_dir_all(p)?;}}fs::copy(p,dest)?;println!("{}",json!({"imported":dest.display().to_string(),"mesh":info(&s)}));}
  ("scene","new")=>{let p=Path::new(arg(a,2)?);ensure!(!p.exists(),"scene exists");scene_save(p,&json!({"version":1,"objects":[]}))?;}
  ("scene","add")=>{let p=Path::new(arg(a,2)?);let mut j=scene_read(p)?;let path=fs::canonicalize(arg(a,3)?)?;let _=glb(&path)?;let v=vec3(opt(a,"--pos","0,0,0"))?;let c=color(opt(a,"--tint","ffffff"))?;let scale=num(opt(a,"--scale","1"))?;ensure!(scale>0.&&scale<=1000.,"invalid scale");let name=opt(a,"--name",path.file_stem().and_then(|x|x.to_str()).unwrap_or("asset"));
   let objs=j["objects"].as_array_mut().unwrap();ensure!(objs.len()<100&&!objs.iter().any(|o|o["name"]==name),"scene limit or duplicate name");
   objs.push(json!({"name":name,"file":path,"position":[v.x,v.y,v.z],"scale":scale,"yaw":num(opt(a,"--yaw","0"))?,"tint":[c.r as f32/255.,c.g as f32/255.,c.b as f32/255.]}));scene_save(p,&j)?;println!("Added {name}");}
  ("scene","bind")=>{let p=Path::new(arg(a,2)?);let mut j=scene_read(p)?;let name=arg(a,3)?;let id=arg(a,4)?.parse::<u64>()?;ensure!(id>0&&id<=9_007_199_254_740_991,"invalid asset ID");let obj=j["objects"].as_array_mut().unwrap().iter_mut().find(|o|o["name"]==name).ok_or_else(||anyhow!("object not found"))?;obj["model_asset_id"]=json!(id);scene_save(p,&j)?;println!("Bound {name} to supplied model asset {id}; ownership/runtime availability not verified");}
  ("scene","export")=>{let p=Path::new(arg(a,2)?);let j=scene_read(p)?;export_scene(&j,Path::new(arg(a,3)?))?;}
  ("scene","terrain")=>{let p=Path::new(arg(a,2)?);let mut j=scene_read(p)?;let t=world::Terrain::from_args(a)?;j["terrain"]=t.json();scene_save(p,&j)?;println!("Added procedural terrain");}
  ("scene","render")=>{let p=Path::new(arg(a,2)?);let j=scene_read(p)?;let mut s=Scene::default();if !j["terrain"].is_null(){add_terrain(&mut s,&world::Terrain::from_json(&j["terrain"])?);}for obj in arr(&j,"objects"){
   let path=obj["file"].as_str().ok_or_else(||anyhow!("invalid scene path"))?;let mut p=vec_json(&obj["position"],[0.;3])?;if !j["terrain"].is_null(){let t=world::Terrain::from_json(&j["terrain"])?;p[1]+=t.h(p[0],p[2]);}merge(&mut s,glb(Path::new(path))?,p,scalar(&obj["scale"],1.)?,scalar(&obj["yaw"],0.)?,vec_json(&obj["tint"],[1.;3])?)?;
  }render_args(&s,a,"scene-preview.png")?;}
  _=>bail!("mesh inspect|render GLB; mesh import GLB DEST; scene new JSON; scene add JSON GLB [--name N --pos=x,y,z --scale N --yaw N --tint RRGGBB]; scene render JSON")
 }Ok(())
}
fn add_terrain(s:&mut Scene,t:&world::Terrain){
 let start=s.mats.len();
 for c in [[0.43,0.61,0.29],[0.49,0.65,0.33],[0.39,0.56,0.28],[0.58,0.51,0.34],[0.22,0.56,0.64]]{
  s.mats.push(Mat{color:c,rough:0.92,..Mat::default()});
 }
 let e=t.extent();
 for z in 0..t.n{for x in 0..t.n{
  let px=-e+x as f32*t.step;let pz=-e+z as f32*t.step;
  let points=[[px,t.h(px,pz),pz],[px+t.step,t.h(px+t.step,pz),pz],[px,t.h(px,pz+t.step),pz+t.step],[px+t.step,t.h(px+t.step,pz+t.step),pz+t.step]];
  let center=[px+t.step*0.5,0.,pz+t.step*0.5];let wet=t.water(center[0],center[2]);
  let m=start+if wet{3}else{(x.wrapping_mul(17)^z.wrapping_mul(31)^t.seed as usize)%3};
  for ids in [[0,2,1],[1,2,3]]{
   let v=ids.map(|i|{let p=points[i];let n=norm([t.h(p[0]-0.2,p[2])-t.h(p[0]+0.2,p[2]),0.4,t.h(p[0],p[2]-0.2)-t.h(p[0],p[2]+0.2)]);Vertex{p,n,uv:[0.;2]}});
   s.tris.push(Tri{v,mat:m});
  }
  if wet{
   let w=points.map(|p|Vertex{p:[p[0],0.,p[2]],n:[0.,1.,0.],uv:[0.;2]});
   for ids in [[0,2,1],[1,2,3]]{s.tris.push(Tri{v:ids.map(|i|w[i]),mat:start+4});}
  }
 }}
}
pub fn terrain_render(a:&[String])->Result<()>{
 let t=world::Terrain::from_args(a)?;let mut s=Scene::default();add_terrain(&mut s,&t);render_args(&s,a,"terrain.png")
}
fn export_scene(j:&Value,out:&Path)->Result<()>{
 ensure!(!out.exists(),"output exists; use a new file");
 ensure!(matches!(out.extension().and_then(|x|x.to_str()),Some("rbxl"|"rbxlx")),"output must be .rbxlx or .rbxl");
 let mut d=init();let ws=resolve(&d,"Workspace")?;let service=resolve(&d,"ServerScriptService")?;
 let terrain=if j["terrain"].is_null(){None}else{Some(world::Terrain::from_json(&j["terrain"])?)};
 if let Some(t)=&terrain{
  let args=vec!["terrain".into(),"apply".into(),"--cells".into(),t.n.to_string(),"--step".into(),t.step.to_string(),"--relief".into(),t.amplitude.to_string(),"--seed".into(),t.seed.to_string(),if t.river{"--river".into()}else{"--no-river".into()}];
  world::mutate_world(&mut d,&args)?;
  let old=resolve(&d,"Workspace/Ground")?;d.destroy(old);
  let spawn=resolve(&d,"Workspace/SpawnLocation")?;assign(&mut d,spawn,"CFrame",CFrame::new(Vector3::new(-t.extent()*0.65,t.h(-t.extent()*0.65,0.)+2.,0.),Matrix3::identity()).into());
 }
 let folder=d.insert(ws,InstanceBuilder::new("Folder").with_name("BloxforgeAssets"));
 let mut source=String::from("local AssetService=game:GetService('AssetService')\nlocal InsertService=game:GetService('InsertService')\nlocal folder=workspace:WaitForChild('BloxforgeAssets')\nlocal specs={\n");
 for obj in arr(j,"objects"){
  let name=obj["name"].as_str().ok_or_else(||anyhow!("missing object name"))?;
  ensure!(name.chars().all(|c|c.is_ascii_alphanumeric()||c=='_'||c=='-'||c==' '),"use plain asset name");
  let id=obj["model_asset_id"].as_u64().filter(|i|*i>0&&*i<=9_007_199_254_740_991).ok_or_else(||anyhow!("bind uploaded Roblox model ID for {name} first"))?;
  let asset=glb(Path::new(obj["file"].as_str().ok_or_else(||anyhow!("missing asset file"))?))?;
  let(lo,hi)=bounds(&asset);let mut p=vec_json(&obj["position"],[0.;3])?;let scale=scalar(&obj["scale"],1.)?;
  ensure!(scale>0.&&scale<=1000.,"invalid scale");
  if let Some(t)=&terrain{p[1]+=t.h(p[0],p[2]);}
  let yaw=scalar(&obj["yaw"],0.)?;let tint=vec_json(&obj["tint"],[1.;3])?;
  ensure!(tint.iter().all(|x|(0.0..=1.0).contains(x)),"invalid tint");
  let sz=mul(sub(hi,lo),scale);ensure!(sz.iter().all(|x|*x>0.),"invalid asset bounds");
  let center=mul(add(lo,hi),scale*0.5);let (s,c)=yaw.to_radians().sin_cos();
  let pos=add(p,[center[0]*c+center[2]*s,center[1],-center[0]*s+center[2]*c]);
  unique(&d,folder,name)?;
  d.insert(folder,part(name,Vector3::new(pos[0],pos[1],pos[2]),Vector3::new(sz[0],sz[1],sz[2]),Color3uint8::new(180,158,115)).with_property("CanCollide",false).with_property("Transparency",0.65f32).with_property("CFrame",CFrame::new(Vector3::new(pos[0],pos[1],pos[2]),Matrix3::new(Vector3::new(c,0.,s),Vector3::new(0.,1.,0.),Vector3::new(-s,0.,c)))));
  source.push_str(&format!("{{name={name:?},id={id},x={},y={},z={},yaw={},width={},tint=Color3.new({},{},{})}},\n",pos[0],pos[1],pos[2],yaw,sz[0],tint[0],tint[1],tint[2]));
 }
 source.push_str(r#"}
for _,s in ipairs(specs) do
 local marker=folder:FindFirstChild(s.name)
 local ok,model=pcall(function() return AssetService:LoadAssetAsync(s.id) end)
 if not ok then ok,model=pcall(function() return InsertService:LoadAsset(s.id) end) end
 if not ok or not model or not model:IsA("Model") then
  warn("Bloxforge missing asset",s.name)
  continue
 end
 local loaded,err=pcall(function()
  local count=0
  for _,v in model:GetDescendants() do
   if v:IsA("LuaSourceContainer") then v:Destroy()
   elseif v:IsA("BasePart") then
    v.Anchored=true
    if v:IsA("MeshPart") then count+=1 end
    v.Color=Color3.new(v.Color.R*s.tint.R,v.Color.G*s.tint.G,v.Color.B*s.tint.B)
   end
  end
  assert(count>0,"No MeshPart in asset")
  local _,size=model:GetBoundingBox()
  assert(size.X>0)
  model:ScaleTo(model:GetScale()*s.width/size.X)
  model:PivotTo(model:GetPivot()*CFrame.Angles(0,math.rad(s.yaw),0))
  local box=model:GetBoundingBox()
  model:PivotTo(model:GetPivot()+(Vector3.new(s.x,s.y,s.z)-box.Position))
  model.Name=s.name.."_Mesh"
  model.Parent=folder
  if marker then marker:Destroy() end
 end)
 if not loaded then model:Destroy();warn("Bloxforge load failed",s.name,err) end
end
"#);
 d.insert(service,InstanceBuilder::new("Script").with_name("BloxforgeLoadAssets").with_property("Source",source));
 let r=report(&d);ensure!(r["errors"].as_array().unwrap().is_empty(),"invalid scene");
 check_luau(&d)?;write(&d,out,false)?;
 let check=read(out)?;ensure!(report(&check)["instances"]==r["instances"],"roundtrip mismatch");
 println!("Exported {} | {} instances | runtime assets/terrain not executed",out.display(),r["instances"]);Ok(())
}
fn box_geometry(s:&mut Scene,c:CFrame,size:Vector3,color:V){
 let mat=s.mats.len();s.mats.push(Mat{color,rough:0.8,..Mat::default()});
 let m=c.orientation;let rows=[[m.x.x,m.x.y,m.x.z],[m.y.x,m.y.y,m.y.z],[m.z.x,m.z.y,m.z.z]];
 let rotate=|p:V|[dot(rows[0],p),dot(rows[1],p),dot(rows[2],p)];
 let center=[c.position.x,c.position.y,c.position.z];
 let mut points=[[0.;3];8];
 for i in 0..8{let p=[if i&1==0{-size.x/2.}else{size.x/2.},if i&2==0{-size.y/2.}else{size.y/2.},if i&4==0{-size.z/2.}else{size.z/2.}];points[i]=add(rotate(p),center);}
 for (ids,n) in [([0,4,6,2],[-1.,0.,0.]),([1,3,7,5],[1.,0.,0.]),([0,1,5,4],[0.,-1.,0.]),([2,6,7,3],[0.,1.,0.]),([0,2,3,1],[0.,0.,-1.]),([4,5,7,6],[0.,0.,1.])]{
  let normal=rotate(n);
  for tri in [[ids[0],ids[1],ids[2]],[ids[0],ids[2],ids[3]]]{s.tris.push(Tri{v:tri.map(|i|Vertex{p:points[i],n:normal,uv:[0.;2]}),mat});}
 }
}
pub fn render_place(d:&WeakDom,a:&[String])->Result<()>{
 let mut s=Scene::default();let ws=resolve(d,opt(a,"--root","Workspace"))?;let mut parts=0;let mut proxies=0;let mut partial=0;
 for i in d.descendants_of(ws){
  if !matches!(i.class.as_str(),"Part"|"MeshPart"|"WedgePart"|"CornerWedgePart"|"SpawnLocation"|"TrussPart"|"UnionOperation"){continue;}
  let r=i.referent();let (c,size)=match(prop(d,r,"CFrame"),prop(d,r,"Size")){(Some(Variant::CFrame(c)),Some(Variant::Vector3(s)))=>(c,s),_=>continue};
  if matches!(prop(d,r,"Transparency"),Some(Variant::Float32(t)) if t>=0.98){continue;}
  if matches!(prop(d,r,"Transparency"),Some(Variant::Float32(t)) if t>0.){partial+=1;}
  if ![size.x,size.y,size.z,c.position.x,c.position.y,c.position.z].iter().all(|v|v.is_finite())||size.x<=0.||size.y<=0.||size.z<=0.{continue;}
  let color=match prop(d,r,"Color"){Some(Variant::Color3uint8(c))=>[c.r as f32/255.,c.g as f32/255.,c.b as f32/255.],Some(Variant::Color3(c))=>[c.r,c.g,c.b],_=>[0.6,0.62,0.58]};
  let block=matches!(i.class.as_str(),"Part"|"SpawnLocation")&&!matches!(prop(d,r,"Shape"),Some(Variant::Enum(v)) if v.to_u32()!=1);
  if !block{proxies+=1;}
  box_geometry(&mut s,c,size,color);parts+=1;ensure!(parts<=20000,"preview part limit");
 }
 ensure!(parts>0,"no renderable static parts under root");
 println!("Place preview: {parts} boxes, {proxies} non-box proxies, {partial} partial transparency approximations; no terrain voxels, runtime assets or textures");
 render_args(&s,a,"place-preview.png")
}
