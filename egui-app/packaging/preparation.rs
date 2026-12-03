//! Candidate-only input acquisition and independently approved offline assembly.
use super::{Result,fail,archive,policy,security,metadata,python_tools,run,write_json,Scratch};
use std::{fs,io::Write,path::{Path,PathBuf},process::Command};
use serde_json::json;
fn candidate_paths(release:&Path,version:&str)->(PathBuf,PathBuf,PathBuf,PathBuf){
    let input=release.join(format!("ocr-inputs-{version}-pinned-pip"));
    let input_manifest=release.join(format!("ocr-inputs-{version}-pinned-pip.candidate.json"));
    let target=release.join(format!("ocr-baseline-{version}-pinned-pip-source-only"));
    let output_manifest=release.join(format!("ocr-baseline-{version}-pinned-pip-source-only.candidate.json"));
    (input,input_manifest,target,output_manifest)
}
fn approval(o:&policy::Options,input:&Path,manifest:&Path)->Result<(PathBuf,PathBuf,String)>{
    if let Some(digest)=&o.input_digest{return Ok((input.into(),manifest.into(),digest.clone()));}
    let values=security::scoped_values(&["BANDO_OCR_INPUT_DIR","BANDO_OCR_INPUT_MANIFEST","BANDO_OCR_INPUT_SHA256"])?;
    Ok((PathBuf::from(&values[0]),PathBuf::from(&values[1]),values[2].clone()))
}
fn exact_lock(repo:&Path,inputs:&Path)->Result<()>{
    let lock=inputs.join("requirements.lock");
    if archive::hash_file(&lock)?!=archive::hash_file(&repo.join("security/ocr/requirements.lock"))?{
        return fail("Offline requirements.lock differs from committed CI inventory");
    }
    metadata::parse_lock(&fs::read_to_string(lock)?)?;
    Ok(())
}
fn candidate_inventory(root:&Path,out:&Path)->Result<()>{
    let hashes=archive::tree_hashes(root)?;
    if hashes.is_empty(){return fail("Empty OCR candidate");}
    if hashes.keys().any(|p|p.to_ascii_lowercase().starts_with("runtime/lib/site-packages/")&&p.to_ascii_lowercase().ends_with(".pyc")){return fail("OCR candidate contains unexpected standalone Python bytecode");}
    let entries=hashes.into_iter().map(|(path,sha256)|json!({"path":path,"sha256":sha256})).collect::<Vec<_>>();
    let data=serde_json::to_vec_pretty(&json!({"schemaVersion":1,"files":entries}))?;
    let mut file=fs::OpenOptions::new().write(true).create_new(true).open(out)?;
    file.write_all(&data)?;file.write_all(b"\n")?;file.sync_all()?;
    println!("[CANDIDATE ONLY] {}\n[CANDIDATE SHA256] {}",out.display(),archive::hash_file(out)?);
    println!("Independent review required. This is NOT an approval.");
    Ok(())
}
fn resume_candidate(repo:&Path,target:&Path,review:&Path)->Result<bool>{
    let exists=fs::symlink_metadata(target).is_ok();let recorded=fs::symlink_metadata(review).is_ok();
    if !exists&&!recorded{return Ok(false);}
    if !exists||!recorded{return fail("Incomplete previous candidate or review record; preserve both for independent review");}
    // This digest only rechecks the previously recorded candidate bytes.
    // It is not an independent release approval; no OCR code runs here.
    let digest=archive::hash_file(review)?;
    let recorded=archive::Inventory::load(review,&digest)?;
    recorded.verify_tree(target,&policy::fingerprint(repo)?)?;
    metadata::verify_tree(&repo.join("security/ocr/requirements.lock"),target)?;
    println!("[OCR] Existing candidate unchanged; no rebuild. Independent approval still required.");
    println!("[CANDIDATE SHA256] {digest}");
    Ok(true)
}
pub fn execute(repo:&Path,version:&str,o:&policy::Options)->Result<()>{
    let release=repo.join("release");
    fs::create_dir_all(&release)?;archive::directory(&release)?;
    let (input,input_manifest,target,output_manifest)=candidate_paths(&release,version);
    let scratch=Scratch::new(&release)?;
    if o.prepare_inputs{
        return super::timed("OCR candidate input acquisition",||super::acquisition::prepare(repo,&scratch.0,&input,&input_manifest));
    }
    if resume_candidate(repo,&target,&output_manifest)?{return Ok(());}
    let (root,manifest,digest)=approval(o,&input,&input_manifest)?;
    let approved=archive::Inventory::load_inputs(&manifest,&digest)?;
    // Lock mismatch can be rejected before scanning/copying the large wheelhouse.
    exact_lock(repo,&root)?;
    let (_,pip_digest)=python_tools::pip_spec(repo)?;
    python_tools::verify_input_pip(&root,&pip_digest)?;
    let copied=scratch.0.join("inputs");
    super::timed("approved OCR input staging and independent readback",||approved.stage_verified_inputs(&root,&copied))?;
    exact_lock(repo,&copied)?;
    python_tools::verify_input_pip(&copied,&pip_digest)?;
    let bootstrap=scratch.0.join("offline-pip");
    archive::extract(&copied.join(python_tools::PIP_INPUT),&bootstrap)?;
    let stage=scratch.0.join("ocr");fs::create_dir(&stage)?;
    let runtime=stage.join("runtime");archive::extract(&copied.join("python-embed.zip"),&runtime)?;
    let python=runtime.join("python.exe");archive::regular(&python)?;
    archive::regular(&runtime.join("python311._pth"))?;
    let site=runtime.join("Lib/site-packages");fs::create_dir_all(&site)?;
    fs::write(runtime.join("python311._pth"),"python311.zip\r\n.\r\nLib\\site-packages\r\nimport site\r\n")?;
    // Only execute the independently approved copy. No network/index.
    run(Command::new(&python).current_dir(&scratch.0).env("PYTHONDONTWRITEBYTECODE","1").env("PYTHONNOUSERSITE","1")
        .env("PIP_CONFIG_FILE","NUL")
        .args(["-I","-B","-X","utf8","-c",python_tools::RUN_OFFLINE_PIP]).arg(&bootstrap)
        .args(["--isolated","install","--no-index","--find-links"]).arg(copied.join("wheels"))
        .args(["--require-hashes","--only-binary=:all:","--no-cache-dir","--no-compile","--disable-pip-version-check","--target"])
        .arg(&site).arg("-r").arg(copied.join("requirements.lock")))?;
    archive::copy_tree(&copied.join("models"),&stage.join("models"))?;
    fs::write(stage.join("bando-runtime-id.txt"),format!("{}\r\n",policy::fingerprint(repo)?))?;
    write_json(&stage.join("bundle-info.json"),&json!({"runtime":"Embedded CPython 3.11 x64","models":["PP-OCRv5_mobile_det","korean_PP-OCRv5_mobile_rec"],"employee_python_required":false}))?;
    for file in archive::required(){archive::regular(&stage.join(file))?;}
    metadata::verify_tree(&repo.join("security/ocr/requirements.lock"),&stage)?;
    // A generated inventory is a review record only; it cannot authorize release.
    let review=scratch.0.join("candidate.json");
    candidate_inventory(&stage,&review)?;
    archive::publish_new_tree(&stage,&target)?;
    // Publish the review record without overwrite. On interruption, retain
    // the candidate for independent review rather than generate approval.
    super::copy_file(&review,&output_manifest)?;
    println!("[OCR] Candidate prepared: {}",target.display());
    println!("[CANDIDATE SHA256] {}",archive::hash_file(&output_manifest)?);
    Ok(())
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn candidate_inventory_never_overwrites(){
        let s=Scratch::new(&std::env::temp_dir()).unwrap();
        let root=s.0.join("ocr");fs::create_dir(&root).unwrap();
        fs::write(root.join("file"),b"sample").unwrap();
        let out=s.0.join("candidate.json");
        candidate_inventory(&root,&out).unwrap();
        let before=fs::read(&out).unwrap();
        fs::write(root.join("file"),b"changed").unwrap();
        assert!(candidate_inventory(&root,&out).is_err());
        assert_eq!(fs::read(out).unwrap(),before);
    }
    #[test]fn incomplete_candidate_cannot_be_silently_rebuilt(){
        let s=Scratch::new(&std::env::temp_dir()).unwrap();
        let target=s.0.join("ocr");let review=s.0.join("review.json");
        assert!(!resume_candidate(&s.0,&target,&review).unwrap());
        fs::create_dir(&target).unwrap();
        assert!(resume_candidate(&s.0,&target,&review).is_err());
        assert!(target.is_dir());assert!(!review.exists());
    }
    #[test]fn candidate_rejects_standalone_bytecode(){
        let s=Scratch::new(&std::env::temp_dir()).unwrap();
        let root=s.0.join("ocr");
        let site=root.join("runtime/Lib/site-packages");
        fs::create_dir_all(&site).unwrap();
        fs::write(site.join("module.py"),b"pass").unwrap();
        fs::write(site.join("module.pyc"),b"unexpected").unwrap();
        let out=s.0.join("candidate.json");
        assert!(candidate_inventory(&root,&out).is_err());
        assert!(!out.exists());
        fs::remove_file(site.join("module.pyc")).unwrap();
        candidate_inventory(&root,&out).unwrap();
    }
    #[test]fn preparation_paths_are_separate(){
        let (a,b,c,d)=candidate_paths(Path::new("release"),"0.8.2");
        assert_ne!(a,c);assert!(!b.starts_with(a));assert!(!d.starts_with(c));
    }
}
