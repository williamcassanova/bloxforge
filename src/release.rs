use super::*;
use std::time::{SystemTime,UNIX_EPOCH};
fn digest(p:&Path)->Result<String>{
 let result=Command::new("sha256sum").arg(p).output()?;
 ensure!(result.status.success(),"sha256 failed");
 let t=String::from_utf8(result.stdout)?;
 let h=t.split_whitespace().next().unwrap_or("");
 ensure!(h.len()==64&&h.bytes().all(|b|b.is_ascii_hexdigit()),"invalid checksum");
 Ok(h.to_owned())
}
fn label(s:&str)->Result<()>{
 ensure!(!s.is_empty()&&s.len()<=64&&s!="."&&s!=".."&&s.bytes().all(|c|c.is_ascii_alphanumeric()||matches!(c,b'-'|b'_'|b'.')),"invalid release label");Ok(())
}
fn placeid(s:&str)->Result<u64>{let x=s.parse::<u64>()?;ensure!(x>0&&x<=9_007_199_254_740_991,"invalid Roblox place ID");Ok(x)}
fn file_record(p:&Path)->Result<Value>{Ok(json!({"bytes":fs::metadata(p)?.len(),"sha256":digest(p)?}))}
fn verify(dir:&Path)->Result<Value>{
 let m:Value=serde_json::from_str(&fs::read_to_string(dir.join("release.json"))?)?;
 ensure!(m["schema"]==1,"invalid manifest version");
 let files=m["files"].as_object().ok_or_else(||anyhow!("missing files"))?;
 ensure!(files.contains_key("place.rbxl")&&files.contains_key("source.rbxlx"),"missing required release files");
 for (n,expected) in files{
  ensure!(matches!(n.as_str(),"place.rbxl"|"source.rbxlx"|"preview.png"|"test.luau"),"unexpected release file {n}");
  let p=dir.join(n);ensure!(fs::symlink_metadata(&p)?.is_file(),"not regular file {n}");
  ensure!(&file_record(&p)?==expected,"checksum/size mismatch: {n}");
 }
 let d=read(&dir.join("place.rbxl"))?;let r=report(&d);
 ensure!(r["errors"].as_array().unwrap().is_empty()&&r["instances"]==m["instances"],"release structure mismatch");
 Ok(m)
}
fn prepare(d:&WeakDom,a:&[String])->Result<()>{
 let root=Path::new(arg(a,2)?);let version=arg(a,3)?;label(version)?;
 let id=placeid(opt(a,"--place",""))?;
 let dest=root.join(version);ensure!(!dest.exists(),"release already exists");
 let r=report(d);ensure!(r["errors"].as_array().unwrap().is_empty(),"validation failed: {}",r);
 let blocked:Vec<_>=d.descendants().filter(|i|matches!(i.class.as_str(),"EditableImage"|"EditableMesh"|"PartOperation"|"UnionOperation"|"NegateOperation"|"SurfaceAppearance"|"BaseWrap"|"WrapLayer"|"WrapTarget")).map(|i|i.class.as_str().to_owned()).collect();
 ensure!(blocked.is_empty(),"API publishing compatibility requires manual review: {:?}",blocked);
 check_luau(d)?;
 fs::create_dir_all(root)?;
 let tmp=root.join(format!(".staging-{}-{}",version,std::process::id()));fs::create_dir(&tmp)?;
 let result=(||->Result<()>{
  write(d,&tmp.join("source.rbxlx"),false)?;
  write(d,&tmp.join("place.rbxl"),false)?;
  let check=read(&tmp.join("place.rbxl"))?;
  ensure!(report(&check)["instances"]==r["instances"],"binary roundtrip count mismatch");
  let mut files=serde_json::Map::new();
  for n in ["source.rbxlx","place.rbxl"]{files.insert(n.into(),file_record(&tmp.join(n))?);}
  let test=opt(a,"--test","");
  if !test.is_empty(){
   let target=tmp.join("test.luau");fs::copy(test,&target)?;
   runtime::run_tests(Some(&check),&["runtime-test".into(),target.to_string_lossy().into_owned()])?;
   files.insert("test.luau".into(),file_record(&target)?);
  }
  let preview=opt(a,"--preview","");
  if !preview.is_empty(){
   let p=Path::new(preview);ensure!(fs::metadata(p)?.len()<=20*1024*1024,"preview too large");
   let b=fs::read(p)?;ensure!(b.starts_with(b"\x89PNG\r\n\x1a\n"),"preview must be PNG");fs::write(tmp.join("preview.png"),b)?;
   files.insert("preview.png".into(),file_record(&tmp.join("preview.png"))?);
  }
  let m=json!({"schema":1,"version":version,"engine":env!("CARGO_PKG_VERSION"),"created_unix":SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs(),"place_id":id,"note":opt(a,"--note",""),"instances":r["instances"],"classes":r["classes"],"files":files,"checks":{"structure":true,"luau_compile":true,"binary_roundtrip":true,"mock_test":if test.is_empty(){"not_run"}else{"passed"},"roblox_playtest":"not_run","asset_availability":"not_verified","preview":"user_supplied_optional"},"status":"local_only"});
  fs::write(tmp.join("release.json"),serde_json::to_vec_pretty(&m)?)?;
  verify(&tmp)?;
  fs::rename(&tmp,&dest)?;Ok(())
 })();
 if result.is_err(){let _=fs::remove_dir_all(&tmp);}result?;
 println!("Prepared {} | {} instances | local only",dest.display(),r["instances"]);Ok(())
}
pub fn run(d:Option<&WeakDom>,a:&[String])->Result<()>{
 match arg(a,1)?{
 "prepare"=>prepare(d.ok_or_else(||anyhow!("select place with -p"))?,a),
 "verify"=>{let m=verify(Path::new(arg(a,2)?))?;println!("{}",serde_json::to_string_pretty(&m)?);Ok(())},
 "history"=>{let mut items=Vec::new();for e in fs::read_dir(arg(a,2)?)?{let e=e?;if !e.file_type()?.is_dir()||e.file_name().to_string_lossy().starts_with('.') {continue;}if e.path().join("release.json").is_file(){match verify(&e.path()){Ok(m)=>items.push(m),Err(err)=>items.push(json!({"directory":e.path(),"error":err.to_string()}))}}}items.sort_by_key(|m|m["created_unix"].as_u64().unwrap_or(0));println!("{}",serde_json::to_string_pretty(&items)?);Ok(())},
 "restore"=>{let dir=Path::new(arg(a,2)?);verify(dir)?;let out=Path::new(arg(a,3)?);ensure!(!out.exists(),"destination exists; choose new file");let source=match out.extension().and_then(|x|x.to_str()){Some("rbxl")=>"place.rbxl",Some("rbxlx")=>"source.rbxlx",_=>bail!("output must be rbxl or rbxlx")};fs::copy(dir.join(source),out)?;ensure!(digest(out)?==digest(&dir.join(source))?,"restore checksum mismatch");println!("Restored {} (local only)",out.display());Ok(())},
 "plan"=>{let dir=Path::new(arg(a,2)?);let m=verify(dir)?;let id=m["place_id"].as_u64().ok_or_else(||anyhow!("missing place ID"))?;let id=placeid(&id.to_string())?;let publish=a.iter().any(|x|x=="--publish");println!("{}",serde_json::to_string_pretty(&json!({"dry_run":true,"http_method":"PATCH","url":format!("https://apis.roblox.com/assets/v1/assets/{id}"),"multipart":{"request":{"assetId":id,"assetType":"Place","published":publish},"fileContent":{"path":fs::canonicalize(dir.join("place.rbxl"))?,"content_type":"application/octet-stream","sha256":m["files"]["place.rbxl"]["sha256"]}},"operation_status":"GET https://apis.roblox.com/assets/v1/operations/{operationId}","success_requires":"done true, response present, expected asset and publication state","permission":if publish{"universe:publish"}else{"universe-places:write"},"checks":m["checks"],"network_request_sent":false}))?);Ok(())},
 _=>bail!("release prepare ROOT VERSION --place ID [--test TEST --preview PNG --note TEXT] | release verify DIR | release history ROOT | release restore DIR NEW_FILE | release plan DIR [--publish]")
 }
}
