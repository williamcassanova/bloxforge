use super::*;
const GUIDE:&str=include_str!("../sdk/AGENTS.md");
fn args(xs:&[&str])->Vec<String>{xs.iter().map(|s|s.to_string()).collect()}
fn clean_label(s:&str)->Result<()>{
 ensure!(!s.trim().is_empty()&&s.len()<=80&&!s.chars().any(|c|c.is_control()),"invalid project name");Ok(())
}
fn target(s:&str)->Result<Option<u64>>{
 if s.is_empty(){return Ok(None);}
 let id=s.parse::<u64>()?;ensure!(id>0&&id<=9_007_199_254_740_991,"invalid place ID");Ok(Some(id))
}
fn cfg(root:&Path)->Result<Value>{
 let v:Value=serde_json::from_str(&fs::read_to_string(root.join("bloxforge.json"))?)?;
 ensure!(v["schema"]==1&&v["name"].is_string(),"invalid project configuration");
 ensure!(root.join("place.rbxlx").is_file(),"project source missing");Ok(v)
}
fn create(root:&Path,d:&WeakDom,name:&str,id:Option<u64>)->Result<()>{
 clean_label(name)?;ensure!(!root.exists(),"project already exists");
 let r=report(d);ensure!(r["errors"].as_array().unwrap().is_empty(),"invalid source: {}",r);
 if let Some(parent)=root.parent(){if !parent.as_os_str().is_empty(){fs::create_dir_all(parent)?;}}
 let base=root.file_name().and_then(|s|s.to_str()).ok_or_else(||anyhow!("invalid directory"))?;
 let tmp=root.with_file_name(format!(".{base}.staging-{}",std::process::id()));
 fs::create_dir(&tmp)?;
 let result=(||->Result<()>{
  for n in ["assets","scripts","tests","previews","build","releases"]{fs::create_dir(tmp.join(n))?;}
  write(d,&tmp.join("place.rbxlx"),false)?;
  fs::write(tmp.join("bloxforge.json"),serde_json::to_vec_pretty(&json!({"schema":1,"name":name,"place_id":id,"source":"place.rbxlx","test":"tests/main.luau","engine":env!("CARGO_PKG_VERSION")}))?)?;
  fs::write(tmp.join("AGENTS.md"),GUIDE)?;
  fs::rename(&tmp,root)?;Ok(())
 })();if result.is_err(){let _=fs::remove_dir_all(tmp);}result?;
 println!("Created project {} | {} instances",root.display(),r["instances"]);Ok(())
}
fn check(root:&Path,d:&WeakDom)->Result<Value>{
 let r=report(d);ensure!(r["errors"].as_array().unwrap().is_empty(),"validation failed: {}",r);
 check_luau(d)?;
 let test=root.join("tests/main.luau");let tested=test.is_file();
 if tested{runtime::run_tests(Some(d),&args(&["runtime-test",&test.to_string_lossy()]))?;}
 Ok(json!({"structure":"passed","luau":"passed","mock_test":if tested{"passed"}else{"not_configured"},"instances":r["instances"],"roblox_playtest":"not_run"}))
}
fn schema()->Value{
 json!({"version":env!("CARGO_PKG_VERSION"),"platform":"Termux ARM64","usage":"bloxforge [-p PLACE] COMMAND","output_contract":{"exit_0":"command completed","nonzero":"failed","logs":"human readable unless command specifies JSON"},"commands":[
 {"name":"project new","args":"DIR --name NAME [--place ID]"},
 {"name":"project import","args":"DIR SOURCE --name NAME [--place ID]"},
 {"name":"project status","args":"DIR","output":"JSON"},
 {"name":"project check","args":"DIR"},
 {"name":"project build","args":"DIR"},
 {"name":"project release","args":"DIR VERSION"},
 {"name":"tree","args":"[--depth N --limit N]","place":true},
 {"name":"find","args":"QUERY [--limit N]","place":true},
 {"name":"inspect","args":"PATH","place":true,"output":"JSON"},
 {"name":"batch","args":"JSON_FILE","place":true,"format":"array of argument arrays; atomic XML edit"},
 {"name":"asset generate","args":"KIND OUT.glb [--seed N]"},
 {"name":"asset pack","args":"DIRECTORY [--seed N]"},
 {"name":"mesh inspect","args":"GLB","output":"JSON"},
 {"name":"mesh render","args":"GLB --output PNG [--lighting day|sunset|overcast|studio --aa 1|2]"},
 {"name":"scene export","args":"SCENE.json OUTPUT.rbxlx; requires supplied model asset IDs"},
 {"name":"runtime-test","args":"TRUSTED_TEST.luau","place":"optional"},
 {"name":"audit","args":"[--luau]","place":true},
 {"name":"release verify","args":"DIR","output":"JSON"},
 {"name":"release plan","args":"DIR [--publish]","output":"JSON","network":false}
 ],"capabilities":{"native_xml_binary":true,"procedural_glb":true,"cpu_pbr_preview":true,"offline_mock_runtime":true,"full_roblox_runtime":false,"live_publish":false},"limits":["No exact Roblox rendering or networking","No automatic asset upload","Trusted test scripts only","Release plan does not transmit requests"]})
}
pub fn run(a:&[String])->Result<()>{
 if a[0]=="schema"{println!("{}",serde_json::to_string_pretty(&schema())?);return Ok(());}
 if a[0]=="agent-guide"{print!("{GUIDE}");return Ok(());}
 let action=arg(a,1)?;let root=Path::new(arg(a,2)?);
 match action{
 "new"|"import"=>{
  let name=opt(a,"--name",root.file_name().and_then(|s|s.to_str()).unwrap_or("Untitled"));
  let id=target(opt(a,"--place",""))?;
  let d=if action=="new"{init()}else{read(Path::new(arg(a,3)?))?};
  create(root,&d,name,id)
 },
 "status"=>{
  let c=cfg(root)?;let d=read(&root.join("place.rbxlx"))?;
  println!("{}",serde_json::to_string_pretty(&json!({"project":c,"root":fs::canonicalize(root)?,"structure":report(&d),"test_exists":root.join("tests/main.luau").is_file(),"build_exists":root.join("build/place.rbxl").is_file(),"network":false}))?);Ok(())
 },
 "check"|"build"|"release"=>{
  let c=cfg(root)?;let d=read(&root.join("place.rbxlx"))?;
  if action=="release"{
   let id=c["place_id"].as_u64().ok_or_else(||anyhow!("No place ID configured; create/import with --place ID or explicitly edit project configuration"))?;
   target(&id.to_string())?;
   let version=arg(a,3)?;let releases=root.join("releases");
   let mut cmd=args(&["release","prepare",&releases.to_string_lossy(),version,"--place",&id.to_string()]);
   let test=root.join("tests/main.luau");if test.is_file(){cmd.extend(args(&["--test",&test.to_string_lossy()]));}
   let preview=root.join("previews/approved.png");if preview.is_file(){cmd.extend(args(&["--preview",&preview.to_string_lossy()]));}
   return release::run(Some(&d),&cmd);
  }
  let checks=check(root,&d)?;
  if action=="build"{
   let out=root.join("build/place.rbxl");let temp=root.join(format!("build/.candidate-{}.rbxl",std::process::id()));
   fs::create_dir_all(root.join("build"))?;
   let result=(||->Result<()>{
    write(&d,&temp,false)?;
    let loaded=read(&temp)?;let r=report(&loaded);
    ensure!(r["errors"].as_array().unwrap().is_empty()&&r["instances"]==checks["instances"],"binary roundtrip validation failed");
    if out.exists(){fs::copy(&out,root.join("build/place.rbxl.bak"))?;}
    fs::rename(&temp,&out)?;Ok(())
   })();if result.is_err(){let _=fs::remove_file(temp);}result?;
   println!("Built {} | {} bytes",out.display(),fs::metadata(&out)?.len());
  }
  println!("{}",serde_json::to_string_pretty(&checks)?);Ok(())
 },
 _=>bail!("project new|import|status|check|build|release DIRECTORY")
 }
}
