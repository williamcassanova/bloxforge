use super::*;
use rbx_dom_weak::types::{UDim,UDim2};
pub struct Terrain{pub n:usize,pub step:f32,pub seed:u32,pub amplitude:f32,pub river:bool}
impl Terrain{
 pub fn from_args(a:&[String])->Result<Self>{
  let n=opt(a,"--cells","48").parse::<usize>()?;let step=num(opt(a,"--step","4"))?;let amplitude=num(opt(a,"--relief","12"))?;
  ensure!((8..=96).contains(&n)&&(1.0..=16.0).contains(&step)&&(0.0..=60.0).contains(&amplitude),"terrain limits: cells 8..96, step 1..16, height 0..60");
  Ok(Self{n,step,seed:opt(a,"--seed","42").parse()?,amplitude,river:!a.iter().any(|x|x=="--no-river")})
 }
 pub fn from_json(v:&Value)->Result<Self>{let a=vec!["terrain".into(),"--cells".into(),v["cells"].to_string(),"--step".into(),v["step"].to_string(),"--relief".into(),v["height"].to_string(),"--seed".into(),v["seed"].to_string(),if v["river"]==false{"--no-river".into()}else{"--river".into()}];Self::from_args(&a)}
 pub fn json(&self)->Value{json!({"cells":self.n,"step":self.step,"seed":self.seed,"height":self.amplitude,"river":self.river})}
 pub fn extent(&self)->f32{self.n as f32*self.step/2.}
 pub fn water(&self,x:f32,z:f32)->bool{self.river&&(x-self.river_x(z)).abs()<self.step*1.6}
 fn river_x(&self,z:f32)->f32{self.extent()*0.22+(z/(self.extent()*0.65)).sin()*self.extent()*0.15}
 pub fn h(&self,x:f32,z:f32)->f32{
  let s=self.seed as f32*0.013;let e=self.extent();let edge=((x/e).powi(2)+(z/e).powi(2)).min(2.);
  let hills=((x*0.061+s).sin()*(z*0.048+s*0.7).cos()*0.25+(x*0.12+z*0.09+s).sin()*0.08+0.35)*edge.min(1.4);
  let ground=1.+self.amplitude*hills.max(0.);
  if self.river{let distance=(x-self.river_x(z)).abs();let blend=((distance-self.step*1.4)/(self.step*2.5)).clamp(0.,1.);-1.8+(ground+1.8)*blend*blend*(3.-2.*blend)}else{ground}
 }
}
fn rgb(c:Color3uint8)->Color3{Color3::new(c.r as f32/255.,c.g as f32/255.,c.b as f32/255.)}
fn putpart(d:&mut WeakDom,p:Ref,n:&str,pos:Vector3,s:Vector3,c:Color3uint8,anchored:bool,collision:bool)->Ref{
 d.insert(p,part(n,pos,s,c).with_property("Anchored",anchored).with_property("CanCollide",collision))
}
fn frame(v:Vector3)->CFrame{CFrame::new(v,Matrix3::identity())}
fn script(d:&mut WeakDom,p:Ref,n:&str,src:String)->Result<()>{
 unique(d,p,n)?;d.insert(p,InstanceBuilder::new("Script").with_name(n).with_property("Source",src));Ok(())
}
pub fn mutate_world(d:&mut WeakDom,a:&[String])->Result<()>{
 match (arg(a,0)?,arg(a,1)?){
 ("terrain","apply")=>{
  let t=Terrain::from_args(a)?;let p=resolve(d,"ServerScriptService")?;let name=opt(a,"--name","BloxforgeTerrain");unique(d,p,name)?;
  let mut src=String::from("-- Generated terrain; no global Terrain:Clear()\nlocal T=workspace.Terrain\nlocal cells={\n");
  let e=t.extent();
  for z in 0..t.n{for x in 0..t.n{let px=-e+(x as f32+0.5)*t.step;let pz=-e+(z as f32+0.5)*t.step;let y=t.h(px,pz);src.push_str(&format!("{{{px:.3},{pz:.3},{y:.3},{}}},\n",if t.water(px,pz){"true"}else{"false"}));}}
  src.push_str(&format!("}}\nlocal step={}\nfor i,c in ipairs(cells) do\n local bottom=-12\n local top=c[3]\n T:FillBlock(CFrame.new(c[1],(top+bottom)/2,c[2]),Vector3.new(step,top-bottom,step),c[4] and Enum.Material.Sand or Enum.Material.Grass)\n if c[4] and top<0 then T:FillBlock(CFrame.new(c[1],top/2,c[2]),Vector3.new(step,-top,step),Enum.Material.Water) end\n if i%128==0 then task.wait() end\nend\n",t.step));
  script(d,p,name,src)?;println!("Generated {} terrain columns as Luau; runtime execution required; existing geometry not cleared",t.n*t.n);
 },
 ("rig","r6")=>{
  let p=resolve(d,arg(a,2)?)?;let n=arg(a,3)?;unique(d,p,n)?;let base=vec3(opt(a,"--pos","0,4,0"))?;
  let m=d.insert(p,InstanceBuilder::new("Model").with_name(n));
  let skin=color(opt(a,"--skin","D8AA83"))?;let shirt=color(opt(a,"--shirt","6A8B75"))?;let pants=color(opt(a,"--pants","4D5367"))?;
  let specs=[("HumanoidRootPart",0.,0.,2.,2.,1.,shirt),("Torso",0.,0.,2.,2.,1.,shirt),("Head",0.,1.5,2.,1.,1.,skin),("Left Arm",-1.5,0.,1.,2.,1.,shirt),("Right Arm",1.5,0.,1.,2.,1.,shirt),("Left Leg",-0.5,-2.,1.,2.,1.,pants),("Right Leg",0.5,-2.,1.,2.,1.,pants)];
  let mut refs=Vec::new();
  for (i,(nm,x,y,sx,sy,sz,c)) in specs.into_iter().enumerate(){let r=putpart(d,m,nm,Vector3::new(base.x+x,base.y+y,base.z),Vector3::new(sx,sy,sz),c,i==0,i==1);if i==0{assign(d,r,"Transparency",1f32.into());}else{assign(d,r,"Massless",true.into());}refs.push(r);}
  assign(d,m,"PrimaryPart",refs[0].into());
  let h=d.insert(m,InstanceBuilder::new("Humanoid").with_property("RigType",Enum::from_u32(0)).with_property("DisplayName",n.to_owned()).with_property("RequiresNeck",true));
  d.insert(h,InstanceBuilder::new("Animator"));
  for (nm,pa,ch,c0,c1) in [
    ("RootJoint",0,1,[0.,0.,0.],[0.,0.,0.]),
    ("Neck",1,2,[0.,1.,0.],[0.,-0.5,0.]),
    ("Left Shoulder",1,3,[-1.,0.5,0.],[0.5,0.5,0.]),
    ("Right Shoulder",1,4,[1.,0.5,0.],[-0.5,0.5,0.]),
    ("Left Hip",1,5,[-0.5,-1.,0.],[0.,1.,0.]),
    ("Right Hip",1,6,[0.5,-1.,0.],[0.,1.,0.]) ]{
   let v=|a:[f32;3]|frame(Vector3::new(a[0],a[1],a[2]));
   d.insert(refs[pa],InstanceBuilder::new("Motor6D").with_name(nm).with_property("Part0",refs[pa]).with_property("Part1",refs[ch]).with_property("C0",v(c0)).with_property("C1",v(c1)));
  }
  println!("Created R6 rig with 7 parts, 6 joints, Humanoid and Animator; root anchored for preview");
 },
 ("animation","idle"|"walk")=>{
  let walking=arg(a,1)?=="walk";
  let rig=resolve(d,arg(a,2)?)?;let name=opt(a,"--name",if walking{"BloxforgeWalk"}else{"BloxforgeIdle"});unique(d,rig,name)?;
  for partname in ["HumanoidRootPart","Torso","Head","Left Arm","Right Arm","Left Leg","Right Leg"]{resolve(d,&format!("{}/{}",arg(a,2)?,partname))?;}
  let seq=d.insert(rig,InstanceBuilder::new("KeyframeSequence").with_name(name).with_property("Loop",true).with_property("Priority",Enum::from_u32(if walking{1}else{0})));
  let keys=if walking{vec![(0f32,0.55f32),(0.25,0.),(0.5,-0.55),(0.75,0.),(1.,0.55)]}else{vec![(0f32,0f32),(0.75,0.055),(1.5,0.)]};
  for (time,angle) in keys{
   let k=d.insert(seq,InstanceBuilder::new("Keyframe").with_name(format!("Frame{time}")).with_property("Time",time));
   let root=d.insert(k,InstanceBuilder::new("Pose").with_name("HumanoidRootPart").with_property("CFrame",CFrame::identity()).with_property("Weight",1f32));
   let torso=d.insert(root,InstanceBuilder::new("Pose").with_name("Torso").with_property("CFrame",CFrame::identity()).with_property("Weight",1f32));
   for (i,n) in ["Head","Left Arm","Right Arm","Left Leg","Right Leg"].into_iter().enumerate(){
    let (s,c)=(if i==1||(walking&&i==4){angle}else if i==2||(walking&&i==3){-angle}else{0.}).sin_cos();
    d.insert(torso,InstanceBuilder::new("Pose").with_name(n).with_property("CFrame",CFrame::new(Vector3::new(0.,0.,0.),Matrix3::new(Vector3::new(1.,0.,0.),Vector3::new(0.,c,-s),Vector3::new(0.,s,c)))).with_property("Weight",1f32));
   }
  }
  println!("Created {} KeyframeSequence; Roblox playback/asset registration not tested",if walking{"walk"}else{"idle"});
 },
 ("ui","hud")=>{
  let p=resolve(d,"StarterGui")?;let name=opt(a,"--name","BloxforgeHUD");unique(d,p,name)?;
  let gui=d.insert(p,InstanceBuilder::new("ScreenGui").with_name(name).with_property("ResetOnSpawn",false).with_property("IgnoreGuiInset",false));
  let dim=|xs:f32,xo:i32,ys:f32,yo:i32|UDim2::new(UDim::new(xs,xo),UDim::new(ys,yo));
  let panel=d.insert(gui,InstanceBuilder::new("Frame").with_name("Status").with_property("Position",dim(0.,16,0.,12)).with_property("Size",dim(0.,230,0.,88)).with_property("BackgroundColor3",rgb(Color3uint8::new(244,231,201))).with_property("BorderSizePixel",0i32));
  d.insert(panel,InstanceBuilder::new("UICorner").with_property("CornerRadius",UDim::new(0.,10)));
  d.insert(panel,InstanceBuilder::new("UIStroke").with_property("Color",rgb(Color3uint8::new(124,83,45))).with_property("Thickness",2f32));
  for (i,(n,t)) in [("Title",opt(a,"--title","EVERGLEN")),("Clock","Spring • Monday • 06:00"),("Money","Coins: 100")].into_iter().enumerate(){
   d.insert(panel,InstanceBuilder::new("TextLabel").with_name(n).with_property("Text",t.to_owned()).with_property("Position",dim(0.,10,0.,(i*24+6)as i32)).with_property("Size",dim(1.,-20,0.,24)).with_property("TextSize",if i==0{18f32}else{14f32}).with_property("TextColor3",rgb(Color3uint8::new(78,59,38))).with_property("BackgroundTransparency",1f32).with_property("TextXAlignment",Enum::from_u32(0)));
  }
  println!("Created ScreenGui HUD; static sample labels, not wired to gameplay");
 },
 _=>bail!("terrain apply | rig r6 PARENT NAME | animation idle RIG | ui hud")
 }Ok(())
}
pub fn physics(a:&[String])->Result<()>{
 ensure!(arg(a,1)?=="drop","physics drop [--height 10 --seconds 3 --gravity 196.2 --bounce 0.3]");
 let mut y=num(opt(a,"--height","10"))?;let sec=num(opt(a,"--seconds","3"))?;let g=num(opt(a,"--gravity","196.2"))?;let bounce=num(opt(a,"--bounce","0.3"))?;
 ensure!((0.0..=10000.).contains(&y)&&(0.0..=30.).contains(&sec)&&(0.0..=1000.).contains(&g)&&(0.0..=1.).contains(&bounce),"physics parameters out of range");
 let mut v=0.;let dt=1./120.;let mut resting=false;let mut trace=Vec::new();let mut hits=0;
 for i in 0..=(sec/dt)as usize{if i%12==0{trace.push(json!({"time":i as f32*dt,"height":y,"velocity":v}));}if resting{continue;}v-=g*dt;y+=v*dt;if y<0.{y=0.;if v< -0.1{hits+=1;}v=-v*bounce;if v<g*dt*1.1+0.05{v=0.;resting=true;}}}
 println!("{}",serde_json::to_string_pretty(&json!({"model":"1D point mass + floor, semi-implicit Euler","dt":dt,"contacts":hits,"samples":trace,"roblox_runtime":false}))?);Ok(())
}
