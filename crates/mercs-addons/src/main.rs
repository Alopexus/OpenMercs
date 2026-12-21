use mercs_addons::{Package, Result, Store};
use std::path::{Path, PathBuf};

fn run(args: &[String]) -> Result<()> {
    if matches!(args, [cmd] if cmd == "--build-id") {
        println!(
            "mercs-addons build {}",
            option_env!("MERCS_BUILD_ID").unwrap_or("nogit")
        );
        return Ok(());
    }
    let store = |root: &str| Store::new(Path::new(root));
    let open = |source: &str| Package::open(Path::new(source));
    let value=match args{
 [cmd] if cmd=="--version"=>{println!("mercs-addons {}",env!("CARGO_PKG_VERSION")); return Ok(())},
 [cmd,id,path] if cmd=="scaffold"=>{Package::scaffold(Path::new(path),id)?;open(path)?.inspect()}
 [cmd,source] if cmd=="inspect"||cmd=="validate"=>open(source)?.inspect(),
 [cmd,source,dest] if cmd=="pack"=>{
 let package=open(source)?;
 std::fs::File::create_new(dest).and_then(|mut file|std::io::Write::write_all(&mut file,&package.packed())).map_err(|e|e.to_string())?;
 open(dest)?.inspect()
 }
 [cmd,root,source] if cmd=="install"=>{
 let package=open(source)?;
 store(root)?.install(&package)?;
 package.inspect()
 }
 [cmd,root,profile,sources @ ..] if cmd=="activate"=>store(root)?.activate(profile,&sources.iter().map(PathBuf::from).collect::<Vec<_>>())?.status(),
 [cmd,root,profile,source,digest] if cmd=="enable-checked"=>store(root)?.enable_checked(profile,Path::new(source),Some(digest))?.status(),
 [cmd,root,profile,source] if cmd=="enable"=>store(root)?.enable(profile,Path::new(source))?.status(),
 [cmd,root,profile,id] if cmd=="disable"=>store(root)?.disable(profile,id)?.status(),
 [cmd,root,profile] if cmd=="rollback"=>store(root)?.rollback(profile)?.status(),
 [cmd,root,profile] if cmd=="forget-previous"=>store(root)?.forget_previous(profile)?.status(),
 [cmd,root,profile] if cmd=="status"=>store(root)?.load(profile)?.status(),
 [cmd,root,digest] if cmd=="remove"=>{store(root)?.remove(digest)?;serde_json::json!({"removed":digest})}
 [cmd] if cmd=="snapshot"=>mercs_addons::active()?.status(),
 _=>return Err("mercs-addons scaffold ID NEW_DIR | validate SOURCE | inspect SOURCE | pack SOURCE NEW_ZIP | install ROOT SOURCE | activate ROOT PROFILE [SOURCE ...] | enable ROOT PROFILE SOURCE | disable ROOT PROFILE ID | status ROOT PROFILE | rollback ROOT PROFILE | forget-previous ROOT PROFILE | remove ROOT DIGEST | snapshot".into())
 };
    println!("{value}");
    Ok(())
}
fn main() {
    if let Err(reason) = run(&std::env::args().skip(1).collect::<Vec<_>>()) {
        eprintln!("ADDONS: {reason}");
        std::process::exit(2)
    }
}
