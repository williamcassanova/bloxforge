use super::*;
use std::fmt::Write as FmtWrite;
fn esc(s:&str)->String{s.replace('&',"&amp;").replace('<',"&lt;").replace('>',"&gt;").replace('"',"&quot;").replace('\'',"&apos;")}
fn col(d:&WeakDom,r:Ref,k:&str,default:&str)->String{
 match prop(d,r,k){Some(Variant::Color3(c))=>format!("#{:02x}{:02x}{:02x}",(c.r.clamp(0.,1.)*255.)as u8,(c.g.clamp(0.,1.)*255.)as u8,(c.b.clamp(0.,1.)*255.)as u8),_=>default.into()}
}
fn f(d:&WeakDom,r:Ref,k:&str,default:f32)->f32{match prop(d,r,k){Some(Variant::Float32(x)) if x.is_finite()=>x,_=>default}}
fn dim(d:&WeakDom,r:Ref,k:&str,parent:[f32;2],default:[f32;2])->[f32;2]{
 match prop(d,r,k){Some(Variant::UDim2(x))=>[x.x.scale*parent[0]+x.x.offset as f32,x.y.scale*parent[1]+x.y.offset as f32],_=>default}
}
fn draw(d:&WeakDom,r:Ref,b:[f32;4],s:&mut String,count:&mut usize,skipped:&mut usize)->Result<()>{
 let i=get(d,r);if matches!(prop(d,r,"Visible"),Some(Variant::Bool(false)))||matches!(prop(d,r,"Enabled"),Some(Variant::Bool(false))){return Ok(());}
 let class=i.class.as_str();let mut next=b;
 if matches!(class,"Frame"|"TextLabel"|"TextButton"|"ImageLabel"|"ImageButton"){
  let p=dim(d,r,"Position",[b[2],b[3]],[0.,0.]);let size=dim(d,r,"Size",[b[2],b[3]],[100.,100.]);
  let anchor=match prop(d,r,"AnchorPoint"){Some(Variant::Vector2(v))=>[v.x,v.y],_=>[0.,0.]};
  let (x,y,w,h)=(b[0]+p[0]-anchor[0]*size[0],b[1]+p[1]-anchor[1]*size[1],size[0],size[1]);
  if ![x,y,w,h].iter().all(|v|v.is_finite())||w<=0.||h<=0.{*skipped+=1;return Ok(());}
  next=[x,y,w,h];*count+=1;
  let mut radius=0.;let mut stroke=String::from("none");let mut thickness=0.;
  for ch in i.children(){let c=get(d,*ch);if c.class.as_str()=="UICorner"{if let Some(Variant::UDim(u))=prop(d,*ch,"CornerRadius"){radius=(u.scale*w.min(h)+u.offset as f32).clamp(0.,w.min(h)/2.);}}if c.class.as_str()=="UIStroke"{stroke=col(d,*ch,"Color","#9b7849");thickness=f(d,*ch,"Thickness",1.).clamp(0.,20.);}}
  let fill=col(d,r,"BackgroundColor3","#ffffff");let opacity=(1.-f(d,r,"BackgroundTransparency",0.)).clamp(0.,1.);
  write!(s,"<rect x='{x:.2}' y='{y:.2}' width='{w:.2}' height='{h:.2}' rx='{radius:.2}' fill='{fill}' fill-opacity='{opacity}' stroke='{stroke}' stroke-width='{thickness}'/>")?;
  if matches!(class,"TextLabel"|"TextButton"){
   if let Some(Variant::String(text))=prop(d,r,"Text"){let font=f(d,r,"TextSize",14.).clamp(6.,100.);let c=col(d,r,"TextColor3","#292929");let (tx,align)=match prop(d,r,"TextXAlignment"){Some(Variant::Enum(e)) if e.to_u32()==0=>(x+2.,"start"),Some(Variant::Enum(e)) if e.to_u32()==1=>(x+w-2.,"end"),_=>(x+w/2.,"middle")};
   write!(s,"<text x='{tx:.2}' y='{:.2}' text-anchor='{align}' dominant-baseline='middle' font-family='sans-serif' font-size='{font}' fill='{c}'>{}</text>",y+h/2.,esc(&text))?;}
  }
  if matches!(class,"ImageLabel"|"ImageButton"){*skipped+=1;}
 }else if !matches!(class,"ScreenGui"|"StarterGui"|"Folder"|"UICorner"|"UIStroke"){*skipped+=1;}
 for ch in i.children(){draw(d,*ch,next,s,count,skipped)?;}
 Ok(())
}
pub fn preview(d:&WeakDom,a:&[String])->Result<()>{
 let w=opt(a,"--width","844").parse::<u32>()?;let h=opt(a,"--height","390").parse::<u32>()?;ensure!((100..=4096).contains(&w)&&(100..=4096).contains(&h),"invalid viewport");
 let r=resolve(d,opt(a,"--root","StarterGui"))?;let out=Path::new(opt(a,"--output","hud.svg"));ensure!(out.extension().and_then(|x|x.to_str())==Some("svg"),"UI preview uses SVG");
 let mut s=format!("<svg xmlns='http://www.w3.org/2000/svg' width='{w}' height='{h}' viewBox='0 0 {w} {h}'><rect width='100%' height='100%' fill='#849c82'/>");
 let mut count=0;let mut skipped=0;draw(d,r,[0.,0.,w as f32,h as f32],&mut s,&mut count,&mut skipped)?;s.push_str("</svg>");fs::write(out,s)?;
 println!("HUD preview {} | {count} UI elements | {skipped} unsupported/approximate elements; no live layout scripts or images",out.display());Ok(())
}
