use super::*;
pub fn run_tests(d:Option<&WeakDom>,a:&[String])->Result<()>{
 let file=Path::new(arg(a,1)?);
 ensure!(file.is_file()&&fs::metadata(file)?.len()<=2*1024*1024,"missing test or exceeds 2 MB");
 let home=PathBuf::from(env::var("HOME")?);let lune=lune_path(&home)?;fs::create_dir_all(home.join("bloxforge"))?;
 ensure!(lune.is_file(),"Lune unavailable");
 let job=home.join("bloxforge").join(format!("runtime-job-{}",std::process::id()));fs::create_dir(&job)?;
 let result=(||->Result<()>{
  fs::write(job.join("mock.luau"),include_str!("../runtime/mock.luau"))?;
  fs::write(job.join("runner.luau"),include_str!("../runtime/runner.luau"))?;
  fs::copy(file,job.join("test.luau"))?;
  if let Some(place)=d{write(place,&job.join("place.rbxl"),false)?;}
  println!("BLOXFORGE offline mock: trusted tests only; no live Roblox, network or persistent datastore adapter");
  let status=Command::new("timeout").args(["30s","proot-distro","login","ubuntu","--bind",&format!("{}:/mnt/bfruntime",job.display()),"--bind",&format!("{}:/mnt/bftools",lune.parent().unwrap().display()),"--","/mnt/bftools/lune","run","/mnt/bfruntime/runner.luau"]).status()?;
  ensure!(status.success(),"runtime test failed: {status}");Ok(())
 })();let _=fs::remove_dir_all(job);result
}
