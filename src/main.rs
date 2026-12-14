use anyhow::{anyhow,bail,ensure,Context,Result};
use rbx_dom_weak::{WeakDom,InstanceBuilder,ustr,types::{Ref,Variant,Vector3,CFrame,Matrix3,Color3uint8,Color3,Enum}};
use std::{env,fs,io::{BufReader,BufWriter,Write},path::{Path,PathBuf},collections::BTreeMap,process::Command};
use serde_json::{json,Value};
mod preview;
mod mesh;
mod world;
mod sim;
mod pose;
mod gui;
mod runtime;
mod generator;
mod release;
mod sdk;
fn get<'a>(d:&'a WeakDom,r:Ref)->&'a rbx_dom_weak::Instance {d.get_by_ref(r).unwrap()}
fn read(p:&Path)->Result<WeakDom>{
 let f=BufReader::new(fs::File::open(p).with_context(||format!("open {}",p.display()))?);
 Ok(if matches!(p.extension().and_then(|x|x.to_str()),Some("rbxl"|"rbxm")){rbx_binary::from_reader(f)?}else{rbx_xml::from_reader_default(f)?})
}
fn write(d:&WeakDom,p:&Path,backup:bool)->Result<()>{
 let bin=matches!(p.extension().and_then(|x|x.to_str()),Some("rbxl"|"rbxm"));
 if let Some(parent)=p.parent(){if !parent.as_os_str().is_empty(){fs::create_dir_all(parent)?;}}
 let tmp=p.with_extension(format!("tmp-{}",std::process::id()));
 let result=(||->Result<()>{
  let mut f=BufWriter::new(fs::File::create(&tmp)?);
  if bin {rbx_binary::to_writer(&mut f,d,d.root().children())?;}else{rbx_xml::to_writer_default(&mut f,d,d.root().children())?;}
  f.flush()?;drop(f);
  if backup&&p.exists(){fs::copy(p,format!("{}.bak",p.display()))?;}
  fs::rename(&tmp,p)?;Ok(())
 })();if result.is_err(){let _=fs::remove_file(tmp);}result
}
fn resolve(d:&WeakDom,path:&str)->Result<Ref>{
 let mut r=d.root_ref();
 for n in path.split('/').filter(|n|!n.is_empty()){
  let hits:Vec<_>=get(d,r).children().iter().copied().filter(|x|get(d,*x).name==n).collect();
  ensure!(hits.len()==1,"missing or ambiguous path: {} at {}",path,n);
  r=hits[0];
 }Ok(r)
}
fn nonroot(d:&WeakDom,r:Ref)->Result<()> {ensure!(r!=d.root_ref(),"cannot edit DataModel root");Ok(())}
fn unique(d:&WeakDom,parent:Ref,name:&str)->Result<()>{
 ensure!(!name.is_empty()&&!name.contains('/'),"name must be nonempty and cannot contain /");
 ensure!(!get(d,parent).children().iter().any(|r|get(d,*r).name==name),"duplicate name under parent: {}",name);Ok(())
}
fn vec3(s:&str)->Result<Vector3>{
 let v=s.split(',').map(|x|x.parse::<f32>()).collect::<std::result::Result<Vec<_>,_>>()?;
 ensure!(v.len()==3&&v.iter().all(|x|x.is_finite()&&x.abs()<1e8),"expected finite x,y,z");
 Ok(Vector3::new(v[0],v[1],v[2]))
}
fn color(s:&str)->Result<Color3uint8>{
 let s=s.trim_start_matches('#');ensure!(s.len()==6,"expected RRGGBB");
 let x=u32::from_str_radix(s,16)?;Ok(Color3uint8::new((x>>16)as u8,(x>>8)as u8,x as u8))
}
fn num(s:&str)->Result<f32>{let x=s.parse::<f32>()?;ensure!(x.is_finite(),"nonfinite number");Ok(x)}
fn size(s:&str)->Result<Vector3>{let v=vec3(s)?;ensure!(v.x>0.&&v.y>0.&&v.z>0.,"size must be positive");Ok(v)}
fn prop(d:&WeakDom,r:Ref,k:&str)->Option<Variant>{get(d,r).properties.get(&ustr(k)).cloned()}
fn assign(d:&mut WeakDom,r:Ref,k:&str,v:Variant){d.get_by_ref_mut(r).unwrap().properties.insert(ustr(k),v);}
fn cf(d:&WeakDom,r:Ref)->CFrame{match prop(d,r,"CFrame"){Some(Variant::CFrame(v))=>v,_=>CFrame::identity()}}
fn set(d:&mut WeakDom,r:Ref,k:&str,v:&str)->Result<()>{
 nonroot(d,r)?;
 if k=="Name"{let parent=get(d,r).parent();if get(d,r).name!=v{unique(d,parent,v)?;d.get_by_ref_mut(r).unwrap().name=v.into();}return Ok(());}
 let (key,value)=match k {
 "Position"=>("CFrame",CFrame::new(vec3(v)?,cf(d,r).orientation).into()),
 "Size"|"size"=>("Size",size(v)?.into()),
 "Color"|"Color3uint8"=>("Color",color(v)?.into()),
 "Yaw"=>{let a=num(v)?.to_radians();let(s,c)=a.sin_cos();("CFrame",CFrame::new(cf(d,r).position,Matrix3::new(Vector3::new(c,0.,s),Vector3::new(0.,1.,0.),Vector3::new(-s,0.,c))).into())},
 "Anchored"|"CanCollide"|"CanTouch"|"CanQuery"|"CastShadow"|"Disabled"|"StreamingEnabled"=> (k,v.parse::<bool>()?.into()),
 "Material"|"Shape"=>(k,Enum::from_u32(v.parse()?).into()),
 "Transparency"|"Reflectance"=>{let n=num(v)?;ensure!((0.0..=1.0).contains(&n),"expected 0..1");(k,n.into())},
 "Source"|"Text"=>(k,v.to_owned().into()),
 _=>{let old=prop(d,r,k).ok_or_else(||anyhow!("unknown property {}",k))?;let x=match old{
 Variant::Bool(_)=>v.parse::<bool>()?.into(),
 Variant::Float32(_)=>num(v)?.into(),Variant::Float64(_)=>{let n=v.parse::<f64>()?;ensure!(n.is_finite(),"nonfinite");n.into()},
 Variant::Int32(_)=>v.parse::<i32>()?.into(),Variant::Int64(_)=>v.parse::<i64>()?.into(),
 Variant::String(_)=>v.to_owned().into(),Variant::Enum(_)=>Enum::from_u32(v.parse()?).into(),
 Variant::Vector3(_)=>vec3(v)?.into(),Variant::Color3uint8(_)=>color(v)?.into(),
 Variant::Color3(_)=>{let c=color(v)?;Color3::new(c.r as f32/255.,c.g as f32/255.,c.b as f32/255.).into()},
 _=>bail!("unsupported property type {:?}",old.ty())};(k,x)}
 };assign(d,r,key,value);Ok(())
}
fn part(n:&str,p:Vector3,s:Vector3,c:Color3uint8)->InstanceBuilder{
 InstanceBuilder::new("Part").with_name(n).with_property("Size",s).with_property("CFrame",CFrame::new(p,Matrix3::identity())).with_property("Anchored",true).with_property("CanCollide",true).with_property("Color",c).with_property("Material",Enum::from_u32(256))
}
fn init()->WeakDom{
 let mut d=WeakDom::new(InstanceBuilder::new("DataModel"));let root=d.root_ref();
 for n in ["Workspace","Lighting","Players","ReplicatedStorage","ServerScriptService","ServerStorage","StarterGui","StarterPack","StarterPlayer","SoundService"]{
  let mut x=InstanceBuilder::new(n);
  if n=="Workspace"{x=x.with_child(InstanceBuilder::new("Terrain")).with_property("StreamingEnabled",true).with_child(part("Ground",Vector3::new(0.,-0.5,0.),Vector3::new(100.,1.,100.),Color3uint8::new(140,170,112))).with_child(InstanceBuilder::new("SpawnLocation").with_property("Size",Vector3::new(6.,1.,6.)).with_property("Anchored",true).with_property("CFrame",CFrame::new(Vector3::new(0.,0.5,0.),Matrix3::identity())));}
  if n=="StarterPlayer"{x=x.with_child(InstanceBuilder::new("StarterPlayerScripts"));}
  d.insert(root,x);
 }d
}
fn arg<'a>(a:&'a[String],i:usize)->Result<&'a str>{a.get(i).map(String::as_str).ok_or_else(||anyhow!("missing argument {}",i))}
fn opt<'a>(a:&'a[String],key:&str,default:&'a str)->&'a str{
 for (i,s) in a.iter().enumerate(){if s==key{return a.get(i+1).map(String::as_str).unwrap_or(default);}if let Some(v)=s.strip_prefix(&format!("{}=",key)){return v;}}default
}
fn report(d:&WeakDom)->Value{
 let mut counts=BTreeMap::new();let mut errors=Vec::new();
 for i in d.descendants(){if i.referent()==d.root_ref(){continue;}*counts.entry(i.class.as_str().to_owned()).or_insert(0usize)+=1;
  for (k,v) in &i.properties{if let Variant::Ref(r)=v{if r.is_some()&&d.get_by_ref(*r).is_none(){errors.push(format!("{}: dangling {}",d.full_path_of(i.referent(),"/"),k));}}}
 }
 if resolve(d,"Workspace").is_err(){errors.push("Workspace missing or ambiguous".into());}
 json!({"instances":counts.values().sum::<usize>(),"classes":counts,"errors":errors})
}
fn mutate(d:&mut WeakDom,a:&[String])->Result<()>{
 match arg(a,0)? {
 "terrain"|"rig"|"animation"|"ui"=>world::mutate_world(d,a)?,
 "material"=>{let r=resolve(d,arg(a,1)?)?;let c=opt(a,"--color","");let m=opt(a,"--material","");let t=opt(a,"--transparency","");let f=opt(a,"--reflectance","");ensure!(!c.is_empty()||!m.is_empty()||!t.is_empty()||!f.is_empty(),"material requires an option");if !c.is_empty(){set(d,r,"Color",c)?;}if !m.is_empty(){let id=match m{"Plastic"=>"256","SmoothPlastic"=>"272","Wood"=>"512","WoodPlanks"=>"528","Grass"=>"1280","Ground"=>"1360","Concrete"=>"816","Metal"=>"1088","Glass"=>"1568",_=>m};set(d,r,"Material",id)?;}if !t.is_empty(){set(d,r,"Transparency",t)?;}if !f.is_empty(){set(d,r,"Reflectance",f)?;}},
 "set"=>{let r=resolve(d,arg(a,1)?)?;set(d,r,arg(a,2)?,arg(a,3)?)?;},
 "add-part"=>{let p=resolve(d,arg(a,1)?)?;let n=arg(a,2)?;unique(d,p,n)?;d.insert(p,part(n,vec3(opt(a,"--pos","0,2,0"))?,size(opt(a,"--size","4,1,4"))?,color(opt(a,"--color","a7ba89"))?));},
 "add-model"|"add-folder"=>{let p=resolve(d,arg(a,1)?)?;let n=arg(a,2)?;unique(d,p,n)?;d.insert(p,InstanceBuilder::new(if a[0]=="add-model"{"Model"}else{"Folder"}).with_name(n));},
 "script"=>{let p=resolve(d,arg(a,1)?)?;let n=arg(a,2)?;let code=fs::read_to_string(arg(a,3)?)?;let cls=opt(a,"--class","Script");ensure!(matches!(cls,"Script"|"LocalScript"|"ModuleScript"),"invalid script class");
 let path=format!("{}/{}",arg(a,1)?,n);if let Ok(r)=resolve(d,&path){ensure!(get(d,r).class.as_str()==cls,"script class mismatch");assign(d,r,"Source",code.into());}else{unique(d,p,n)?;d.insert(p,InstanceBuilder::new(cls).with_name(n).with_property("Source",code));}},
 "remove"=>{let r=resolve(d,arg(a,1)?)?;nonroot(d,r)?;ensure!(get(d,r).parent()!=d.root_ref(),"cannot remove top-level service");d.destroy(r);},
 "clone"=>{let r=resolve(d,arg(a,1)?)?;nonroot(d,r)?;let p=resolve(d,arg(a,2)?)?;let n=arg(a,3)?;unique(d,p,n)?;let c=d.clone_within(r);d.get_by_ref_mut(c).unwrap().name=n.into();d.transfer_within(c,p);},
 "move"=>{let r=resolve(d,arg(a,1)?)?;let p=resolve(d,arg(a,2)?)?;nonroot(d,r)?;ensure!(get(d,r).parent()!=d.root_ref(),"cannot move top-level service");let mut x=p;loop{ensure!(x!=r,"cannot move into self/descendant");if x==d.root_ref(){break;}x=get(d,x).parent();}if p!=get(d,r).parent(){unique(d,p,&get(d,r).name)?;d.transfer_within(r,p);}},
 _=>bail!("unknown mutation {}",a[0])
 }Ok(())
}
fn lune_path(home:&Path)->Result<PathBuf>{
 let p=env::var_os("BLOXFORGE_LUNE").map(PathBuf::from).unwrap_or_else(||home.join("bloxforge/tools/lune"));
 ensure!(p.is_file(),"Lune executable not found; set BLOXFORGE_LUNE to the path of a Linux Lune binary named lune");
 let p=fs::canonicalize(p)?;
 ensure!(p.file_name().and_then(|x|x.to_str())==Some("lune"),"Lune binary must be named lune");
 Ok(p)
}
fn check_luau(d:&WeakDom)->Result<()>{
 let home=PathBuf::from(env::var("HOME")?);let lune=lune_path(&home)?;fs::create_dir_all(home.join("bloxforge"))?;
 ensure!(lune.is_file(),"Lune not installed: {}",lune.display());
 let job=home.join("bloxforge").join(format!("rust-check-{}",std::process::id()));fs::create_dir(&job)?;
 let result=(||->Result<()>{
 let mut n=0;for x in d.descendants(){if matches!(x.class.as_str(),"Script"|"LocalScript"|"ModuleScript"){if let Some(Variant::String(src))=x.properties.get(&ustr("Source")){fs::write(job.join(format!("script{n}.luau")),src)?;n+=1;}}}
 fs::write(job.join("check.luau"),format!("local fs=require('@lune/fs')\nlocal l=require('@lune/luau')\nfor i=0,{}-1 do local p='/mnt/bfjob/script'..i..'.luau';local ok,err=pcall(l.compile,fs.readFile(p));assert(ok,p..': '..tostring(err)) end\nprint('Luau compiled: {}')\n",n,n))?;
 let status=Command::new("proot-distro").args(["login","ubuntu","--bind",&format!("{}:/mnt/bfjob",job.display()),"--bind",&format!("{}:/mnt/bftools",lune.parent().unwrap().display()),"--","/mnt/bftools/lune","run","/mnt/bfjob/check.luau"]).status()?;ensure!(status.success(),"Luau compilation failed");Ok(())
 })();let _=fs::remove_dir_all(job);result
}
fn help(){println!("BLOXFORGE Rust {}\nUsage: bloxforge [-p FILE] COMMAND\ninit | import SOURCE | tree [--depth N] [--limit N] | find QUERY | inspect PATH | set PATH PROPERTY VALUE\nadd-part PARENT NAME [--pos=x,y,z --size=x,y,z --color=RRGGBB]\nmaterial PATH [--color RRGGBB --material Wood --transparency 0 --reflectance 0]\nadd-model PARENT NAME | add-folder PARENT NAME | script PARENT NAME FILE [--class Script]\nclone PATH PARENT NEW_NAME | move PATH PARENT | remove PATH | batch JSON_FILE\nvalidate [--luau] | build [--output FILE] [--skip-luau] | export FILE\nrender [--output preview.svg] [--width 1000] [--height 700]\nmesh inspect|render GLB | mesh import GLB DEST\nPNG options: --lighting day|sunset|overcast|studio --aa 1|2 --shadow 256..1536 --softness 0..3 --exposure N --no-ao\nscene new JSON | scene add JSON GLB | scene terrain JSON | scene render JSON\nscene bind JSON NAME MODEL_ASSET_ID | scene export JSON PLACE.rbxlx\nterrain render [--cells N --step N --relief N --output PNG] | terrain apply [options]\nrig r6 PARENT NAME | animation idle|walk RIG_PATH | animation sample RIG_PATH SEQUENCE --time N --output PNG\nui hud | ui preview --output SVG | physics drop\nsimulate [--seconds N --gravity N --bounce N --output FILE] | audit [--luau]\nruntime-test TRUSTED_TEST.luau (optional -p PLACE)\nluau-test TRUSTED_TEST.luau | render --output FILE.png [--root Workspace/MODEL]\nasset list | asset generate KIND OUT.glb [--seed N] | asset pack DIRECTORY [--seed N]\nrelease prepare ROOT VERSION --place ID [--test FILE --preview PNG --note TEXT]\nrelease verify DIR | release history ROOT | release restore DIR NEW_FILE | release plan DIR [--publish]\nproject new DIR --name NAME [--place ID] | project import DIR SOURCE [--place ID]\nproject status|check|build DIR | project release DIR VERSION | schema | agent-guide\nassets FILE_DIRECTORY | doctor\nEdits are local with .bak backups. No automatic publishing.",env!("CARGO_PKG_VERSION"));}
fn run()->Result<()>{
 let mut a:Vec<String>=env::args().skip(1).collect();let mut path=PathBuf::from("place.rbxlx");
 if a.first().map(|x|x=="-p"||x=="--project").unwrap_or(false){path=PathBuf::from(arg(&a,1)?);a.drain(0..2);}
 let cmd=a.first().map(String::as_str).unwrap_or("--help");
 if cmd=="--help"||cmd=="help"{help();return Ok(());}
 if cmd=="--version"{println!("{}",env!("CARGO_PKG_VERSION"));return Ok(());}
 if cmd=="runtime-test"&&!env::args().skip(1).next().map(|v|v=="-p"||v=="--project").unwrap_or(false){return runtime::run_tests(None,&a);}
 if cmd=="release"&&a.get(1).map(String::as_str)!=Some("prepare"){return release::run(None,&a);}
 if matches!(cmd,"project"|"schema"|"agent-guide"){return sdk::run(&a);}
 if cmd=="asset"{return generator::run(&a);}
 if cmd=="luau-test"{return sim::test_luau(&a);}
 if cmd=="physics"{return world::physics(&a);}
 if cmd=="terrain"&&a.get(1).map(String::as_str)==Some("render"){return mesh::terrain_render(&a);}
 if cmd=="mesh"||cmd=="scene"{return mesh::command(&a);}
 if cmd=="doctor"{println!("{}",json!({"core":"Rust","architecture":env::consts::ARCH,"xml":true,"binary":true,"preview":"SVG place geometry + textured GLB CPU PNG","roblox_runtime":false,"auto_publish":false}));return Ok(());}
 if cmd=="assets"{let dir=Path::new(arg(&a,1)?);let mut items=Vec::new();for e in fs::read_dir(dir)?{let e=e?;let p=e.path();if p.is_file()&&matches!(p.extension().and_then(|x|x.to_str()),Some("glb"|"gltf"|"obj"|"fbx"|"png"|"blend")){items.push(json!({"file":p.display().to_string(),"bytes":e.metadata()?.len()}));}}println!("{}",serde_json::to_string_pretty(&items)?);return Ok(());}
 if cmd=="init"||cmd=="import"{ensure!(!path.exists(),"project exists");let d=if cmd=="init"{init()}else{read(Path::new(arg(&a,1)?))?};write(&d,&path,false)?;println!("Created {}",path.display());return Ok(());}
 let mut d=read(&path)?;
 match cmd{
 "tree"|"find"=>{let max=opt(&a,"--limit","100").parse::<usize>()?;let depth=opt(&a,"--depth","2").parse::<usize>()?;let query=if cmd=="find"{arg(&a,1)?.to_lowercase()}else{String::new()};let mut count=0;for x in d.descendants(){if x.referent()==d.root_ref(){continue;}let p=d.full_path_of(x.referent(),"/");if cmd=="tree"&&p.split('/').count()>depth{continue;}if cmd=="find"&&!format!("{} {}",p,x.class).to_lowercase().contains(&query){continue;}if count>=max{println!("... limit reached");break;}println!("/{p} [{}]",x.class);count+=1;}},
 "inspect"=>{let r=resolve(&d,arg(&a,1)?)?;let x=get(&d,r);let props:BTreeMap<_,_>=x.properties.iter().map(|(k,v)|(k.as_str().to_owned(),format!("{v:?}"))).collect();println!("{}",serde_json::to_string_pretty(&json!({"name":x.name,"class":x.class.as_str(),"properties":props,"children":x.children().iter().map(|r|&get(&d,*r).name).collect::<Vec<_>>()}))?);},
 "validate"=>{let r=report(&d);println!("{}",serde_json::to_string_pretty(&r)?);ensure!(r["errors"].as_array().unwrap().is_empty(),"validation failed");if a.iter().any(|s|s=="--luau"){check_luau(&d)?;}},
 "build"=>{let r=report(&d);ensure!(r["errors"].as_array().unwrap().is_empty(),"validation failed: {}",r);if !a.iter().any(|s|s=="--skip-luau"){check_luau(&d)?;}let default=path.with_extension("rbxl");let out=PathBuf::from(opt(&a,"--output",default.to_str().unwrap()));ensure!(out.extension().and_then(|x|x.to_str())==Some("rbxl"),"build output must be .rbxl");ensure!(out!=path,"output must differ from input");write(&d,&out,true)?;let check=read(&out)?;ensure!(report(&check)["instances"]==r["instances"],"roundtrip count mismatch");println!("Built {} | {} instances | {} bytes",out.display(),r["instances"],fs::metadata(&out)?.len());},
 "export"=>{let out=Path::new(arg(&a,1)?);ensure!(out!=path,"choose different output");write(&d,out,true)?;println!("Exported {}",out.display());},
 "render"=>{if opt(&a,"--output","preview.svg").ends_with(".png"){mesh::render_place(&d,&a)?;}else{preview::render(&d,Path::new(opt(&a,"--output","preview.svg")),opt(&a,"--width","1000").parse()?,opt(&a,"--height","700").parse()?)?;}},
 "simulate"=>sim::simulate(&d,&a)?,
 "audit"=>sim::audit(&d,&a)?,
 "release"=>release::run(Some(&d),&a)?,
 "runtime-test"=>runtime::run_tests(Some(&d),&a)?,
 "animation" if a.get(1).map(String::as_str)==Some("sample")=>pose::sample(&mut d,&a)?,
 "ui" if a.get(1).map(String::as_str)==Some("preview")=>gui::preview(&d,&a)?,
 "batch"=>{let commands:Vec<Vec<String>>=serde_json::from_str(&fs::read_to_string(arg(&a,1)?)?)?;for c in &commands{mutate(&mut d,c)?;}write(&d,&path,true)?;println!("Applied {} edits atomically",commands.len());},
 _=>{mutate(&mut d,&a)?;write(&d,&path,true)?;println!("Saved {}",path.display());}
 }Ok(())
}
fn main(){if let Err(e)=run(){eprintln!("ERROR: {e:#}");std::process::exit(1);}}
