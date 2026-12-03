//! Native release candidate. The application binary never links this module.
mod archive;
mod metadata;
mod policy;
mod security;
mod python_tools;
mod preparation;
use std::{env,fs,io,path::{Path,PathBuf},process::{Command,ExitCode}};
use serde_json::{json,Value};
type Result<T> = std::result::Result<T,Box<dyn std::error::Error>>;
fn fail<T>(message:impl Into<String>)->Result<T>{Err(io::Error::other(message.into()).into())}
fn run(command:&mut Command)->Result<()>{
    let status=command.status()?;
    if !status.success(){return fail(format!("Command failed: {:?}: {status}",command.get_program()));}
    Ok(())
}
fn capture(command:&mut Command)->Result<String>{
    let out=command.output()?;
    if !out.status.success(){return fail(format!("Command failed: {:?}",command.get_program()));}
    Ok(String::from_utf8(out.stdout)?.trim().to_owned())
}
fn read_json(path:&Path)->Result<Value>{
    let b=fs::read(path)?;
    Ok(serde_json::from_slice(b.strip_prefix(&[0xef,0xbb,0xbf]).unwrap_or(&b))?)
}
fn write_json(path:&Path,value:&Value)->Result<()>{
    fs::write(path,serde_json::to_vec_pretty(value)?)?;Ok(())
}
struct Scratch(PathBuf);
impl Scratch{
    fn new(parent:&Path)->Result<Self>{
        let path=parent.join(format!("rust-packaging-{}",uuid::Uuid::new_v4()));
        fs::create_dir(&path)?;Ok(Self(path))
    }
}
impl Drop for Scratch{fn drop(&mut self){if let Err(e)=fs::remove_dir_all(&self.0){eprintln!("Temporary packaging cleanup: {e}");}}}
fn copy_file(from:&Path,to:&Path)->Result<()>{
    archive::regular(from)?;
    let mut source=fs::File::open(from)?;
    let mut dest=fs::OpenOptions::new().write(true).create_new(true).open(to)?;
    io::copy(&mut source,&mut dest)?;dest.sync_all()?;Ok(())
}
fn package(repo:&Path,opts:policy::Options)->Result<()>{
    // This program is a candidate until equivalent full/update acceptance.
    if !cfg!(all(target_os="windows",target_arch="x86_64")){return fail("Windows x64 required");}
    let version=policy::version(repo)?;
    if opts.prepare_inputs||opts.prepare_runtime{
        return preparation::execute(repo,&version,&opts);
    }
    if version=="0.8.1"{
        return fail("Historical v0.8.1 implicit fresh-baseline packaging is not a current Rust release mode");
    }
    let release=repo.join("release");
    fs::create_dir_all(&release)?;
    archive::directory(&release)?;
    let scratch=Scratch::new(&release)?;
    let fingerprint=policy::fingerprint(repo)?;
    let selected=policy::select(repo,&release,&fingerprint,&opts)?;
    println!("[PACKAGE] {}",selected.kind());
    let (approval,digest)=security::approval(&opts)?;
    let inventory=archive::Inventory::load(&approval,&digest)?;
    let commit=security::source_ci(repo)?;
    let stage=scratch.0.join("stage");
    fs::create_dir(&stage)?;
    match &selected{
        policy::Source::Full(root)=>{
            inventory.verify_tree(root,&fingerprint)?;
            archive::copy_tree(root,&stage.join("ocr"))?;
            inventory.verify_tree(&stage.join("ocr"),&fingerprint)?;
            metadata::verify_tree(&repo.join("security/ocr/requirements.lock"),&stage.join("ocr"))?;
            security::full_dependency_audit(repo,&scratch.0,&stage.join("ocr"))?;
        }
        policy::Source::Baseline(zip)=>{
            inventory.verify_baseline(zip,&fingerprint)?;
            metadata::verify_zip(&repo.join("security/ocr/requirements.lock"),zip)?;
        }
        policy::Source::Existing(root)=>{
            inventory.verify_tree(root,&fingerprint)?;
            metadata::verify_tree(&repo.join("security/ocr/requirements.lock"),root)?;
        }
    }
    let mut cargo=Command::new("cargo");
    cargo.current_dir(repo).args(["build","--locked","--release","--manifest-path","egui-app/Cargo.toml","--bin","bando-hub-egui","--target","x86_64-pc-windows-msvc","--target-dir","egui-app/target","--no-default-features"]);
    if opts.images{cargo.args(["--features","product-image-migration"]);}
    run(&mut cargo)?;
    let exe=repo.join("egui-app/target/x86_64-pc-windows-msvc/release/bando-hub-egui.exe");
    let exe_hash=archive::hash_file(&exe)?;
    copy_file(&exe,&stage.join("BANDO-HUB.exe"))?;
    copy_file(&repo.join("scripts/RUN_BANDO_HUB.cmd"),&stage.join("RUN_BANDO_HUB.cmd"))?;
    fs::write(stage.join("ocr-required-id.txt"),format!("{fingerprint}\r\n"))?;
    if opts.images{
        let map=read_json(&repo.join("src/tauri-product-images.json"))?;
        let object=map.as_object().ok_or("Invalid product image map")?;
        let names=object.values().map(|v|v.as_str().ok_or("Invalid image filename")).collect::<std::result::Result<std::collections::BTreeSet<_>,_>>()?;
        if names.is_empty(){return fail("Product image map empty");}
        let dir=stage.join("product-images");fs::create_dir(&dir)?;
        let mut hashes=serde_json::Map::new();
        for name in names{
            if !policy::image_name(name){return fail("Invalid product image name");}
            let source=repo.join("public/product-images").join(name);
            if archive::regular(&source)?.len()==0{return fail("Empty product image");}
            let hash=archive::hash_file(&source)?;
            copy_file(&source,&dir.join(name))?;
            hashes.insert(name.to_owned(),json!(hash.to_uppercase()));
        }
        write_json(&dir.join("bando-image-pack.json"),&Value::Object(hashes))?;
    }
    let full=matches!(selected,policy::Source::Full(_));
    let lines=[
        format!("BANDO HUB v{version} - Windows x64"),
        if full{"FULL PACKAGE: extract the entire ZIP before use."}else{"UPDATE ONLY: close the app and extract over the existing compatible installation. Do not delete or replace its ocr folder. If OCR is missing or incompatible, use the full package."}.into(),
        "Run BANDO-HUB.exe directly (RUN_BANDO_HUB.cmd is optional).".into(),
        "Keep the ocr folder next to BANDO-HUB.exe.".into(),
        if opts.images{"MAINTENANCE: import bundled product images into the existing database and remove the verified image pack."}else{"Product images are read from the existing database. Image migration is disabled."}.into(),
        "Close the old app and back up existing business data before upgrading.".into(),
        "This package does not contain, initialize or replace a business database.".into(),
        "The app binds its existing standard production database; the developer TEST launcher is not included.".into(),
    ];
    fs::write(stage.join("README.txt"),lines.join("\r\n")+"\r\n")?;
    write_json(&stage.join("build-info.json"),&json!({"commit":commit,"executableSha256":exe_hash.to_uppercase(),"architecture":"Windows x64","version":version,"packageType":selected.kind(),"productImageMigration":opts.images,"ocrFingerprint":fingerprint}))?;
    let zip=scratch.0.join("candidate.zip");
    let unpacked=scratch.0.join("extracted");
    let expected=archive::tree_hashes(&stage)?;
    archive::write_zip(&stage,&zip)?;
    archive::extract(&zip,&unpacked)?;
    if archive::tree_hashes(&unpacked)?!=expected{return fail("Extracted archive inventory differs from staged files");}
    if archive::hash_file(&unpacked.join("BANDO-HUB.exe"))?!=exe_hash{return fail("Extracted EXE hash mismatch");}
    if full{
        let ocr=unpacked.join("ocr");
        inventory.verify_tree(&ocr,&fingerprint)?;
        run(Command::new(ocr.join("runtime/python.exe")).current_dir(repo).args(["-I","-B","-X","utf8"]).arg(repo.join("scripts/verify-portable-ocr.py")).arg(&ocr).arg(repo.join("src-tauri/resources/ocr/recognize.py")))?;
    }else if unpacked.join("ocr").exists(){return fail("Update unexpectedly includes OCR");}
    security::same_checkout(repo,&commit)?;
    let name=policy::package_name(&version,full,opts.images);
    let final_zip=release.join(name);
    let digest=archive::hash_file(&zip)?;
    archive::publish(&zip,&final_zip)?;
    println!("[RELEASE] {}\n[SHA256] {}",final_zip.display(),digest);
    Ok(())
}
fn main()->ExitCode{
    let result=(||{
        let opts=policy::Options::parse(env::args_os().skip(1))?;
        if opts.help{println!("bando-packager [-Full|-Update] [-BaselineZip PATH] [-PreparedOcrRoot PATH] [-ApprovalManifest PATH -ApprovalSha256 HASH] [-ImportProductImages] | -PrepareOcrInputs | -PrepareOcrRuntime [-InputApprovalSha256 HASH] | -VerifyPackagingPython");return Ok(());}
        let repo=Path::new(env!("CARGO_MANIFEST_DIR")).parent().ok_or("Missing repository root")?;
        if opts.verify_tools{
            if !cfg!(all(target_os="windows",target_arch="x86_64")){return fail("Windows x64 required");}
            let release=repo.join("release");fs::create_dir_all(&release)?;archive::directory(&release)?;
            let scratch=Scratch::new(&release)?;
            python_tools::prepare(repo,&scratch.0,true)?;
            println!("[TOOLS] Verified native bootstrap, isolated CPython, pip and venv import.");
            return Ok(());
        }
        package(repo,opts)
    })();
    match result{Ok(())=>ExitCode::SUCCESS,Err(e)=>{eprintln!("[ERROR] {e}");ExitCode::FAILURE}}
}
