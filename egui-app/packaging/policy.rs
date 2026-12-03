use super::{Result,fail,archive,security};
use std::{ffi::OsString,fs,path::{Path,PathBuf}};
#[derive(Default)]
pub struct Options{
    pub full:bool,pub update:bool,pub images:bool,pub help:bool,
    pub baseline:Option<PathBuf>,pub prepared:Option<PathBuf>,pub approval:Option<PathBuf>,
    pub digest:Option<String>,pub prepare_inputs:bool,pub prepare_runtime:bool,pub verify_tools:bool,pub input_digest:Option<String>,
}
impl Options{
    pub fn parse(args:impl IntoIterator<Item=OsString>)->Result<Self>{
        let mut o=Self::default();let mut it=args.into_iter();
        let mut seen=std::collections::BTreeSet::new();
        while let Some(a)=it.next(){
            let key=a.to_str().ok_or("Invalid option")?.to_ascii_lowercase();
            if !seen.insert(key.clone()){return fail("Repeated packaging option");}
            match key.as_str(){
                "-full"=>o.full=true,"-update"=>o.update=true,"-importproductimages"=>o.images=true,
                "--help"|"-help"|"-h"=>o.help=true,
                "-verifypackagingpython"=>o.verify_tools=true,
                "-baselinezip"=>o.baseline=Some(it.next().ok_or("Missing BaselineZip")?.into()),
                "-preparedocrroot"=>o.prepared=Some(it.next().ok_or("Missing PreparedOcrRoot")?.into()),
                "-approvalmanifest"=>o.approval=Some(it.next().ok_or("Missing ApprovalManifest")?.into()),
                "-approvalsha256"=>o.digest=Some(it.next().ok_or("Missing ApprovalSha256")?.into_string().map_err(|_|"Invalid digest")?),
                "-prepareocrinputs"=>o.prepare_inputs=true,"-prepareocrruntime"=>o.prepare_runtime=true,
                "-inputapprovalsha256"=>o.input_digest=Some(it.next().ok_or("Missing InputApprovalSha256")?.into_string().map_err(|_|"Invalid input approval digest")?),
                _=>return fail(format!("Unknown option: {key}")),
            }
        }
        if o.verify_tools&&seen.len()!=1{return fail("VerifyPackagingPython is an isolated toolchain check");}
        if o.full&&(o.update||o.baseline.is_some())||o.prepared.is_some()&&!o.full{return fail("Conflicting Full/Update/PreparedOcrRoot options");}
        if o.approval.is_some()!=o.digest.is_some(){return fail("Supply both approval parameters");}
        if o.prepare_inputs||o.prepare_runtime{
            if o.prepare_inputs&&o.prepare_runtime||o.full||o.update||o.images||o.baseline.is_some()||o.prepared.is_some()||o.approval.is_some()||o.digest.is_some()||o.prepare_inputs&&o.input_digest.is_some(){return fail("OCR preparation is an isolated candidate operation");}
        }else if o.input_digest.is_some(){return fail("InputApprovalSha256 requires explicit PrepareOcrRuntime");}
        Ok(o)
    }
}
pub fn version(repo:&Path)->Result<String>{
    let manifest=fs::read_to_string(repo.join("egui-app/Cargo.toml"))?;
    let re=regex::Regex::new(r#"(?m)^version\s*=\s*"([0-9]+\.[0-9]+\.[0-9]+)"\s*$"#)?;
    let package=manifest.split("[dependencies]").next().ok_or("Missing manifest")?;
    Ok(re.captures(package).ok_or("Cannot determine package version")?[1].to_owned())
}
pub fn fingerprint(repo:&Path)->Result<String>{
    let mut records=vec!["Windows x64 CPython 3.11|PP-OCRv5_mobile_det|korean_PP-OCRv5_mobile_rec".to_owned()];
    for p in ["security/ocr/requirements.lock","src-tauri/resources/ocr/recognize.py","scripts/build-fresh-ocr.py"]{
        records.push(format!("{p}:{}",archive::hash_file(&repo.join(p))?));
    }
    Ok(archive::hash_bytes(records.join("\n").as_bytes()))
}
pub fn image_name(name:&str)->bool{
    !name.is_empty()&&name!="."&&name!=".."&&name.bytes().all(|b|b.is_ascii_alphanumeric()||b"_.-".contains(&b))&&archive::safe_relative(name)
}
pub fn package_name(version:&str,full:bool,images:bool)->String{
    format!("BANDO-HUB-v{version}-{}x64{}.zip",if full{"windows-"}else{"update-"},if images{"-image-migration"}else{""})
}
pub enum Source{Full(PathBuf),Baseline(PathBuf),Existing(PathBuf)}
impl Source{pub fn kind(&self)->&str{if matches!(self,Self::Full(_)){"full"}else{"update"}}}
fn compatible(root:&Path,fingerprint:&str)->bool{
    archive::directory(root).is_ok()&&archive::required().iter().all(|p|archive::regular(&root.join(p)).is_ok())&&
        fs::read_to_string(root.join("bando-runtime-id.txt")).is_ok_and(|s|s.trim()==fingerprint)
}
pub fn select(repo:&Path,release:&Path,fingerprint:&str,o:&Options)->Result<Source>{
    if !o.full{
        if let Some(path)=&o.baseline{
            if !archive::baseline_compatible(path,fingerprint)?{return fail("Specified full ZIP is incompatible");}
            return Ok(Source::Baseline(path.clone()));
        }
        let re=regex::Regex::new(r"^BANDO-HUB-v[0-9]+\.[0-9]+\.[0-9]+-windows-x64(?:-image-migration)?\.zip$")?;
        let mut candidates=Vec::new();
        for item in fs::read_dir(release)?{
            let item=item?;if re.is_match(&item.file_name().to_string_lossy()){
                if let Ok(m)=archive::regular(&item.path()){candidates.push((m.modified()?,item.path()));}
            }
        }
        candidates.sort_by(|a,b|b.cmp(a));
        for (_,p) in candidates{if archive::baseline_compatible(&p,fingerprint).unwrap_or(false){return Ok(Source::Baseline(p));}}
    }
    let configured=security::env_value("BANDO_OCR_RUNTIME_DIR")?.map(PathBuf::from);
    let cache=release.join(format!("ocr-cache-{fingerprint}"));
    if o.update{
        for p in configured.into_iter().chain([cache,release.join("ocr"),repo.join("ocr")]){
            if compatible(&p,fingerprint){return Ok(Source::Existing(p));}
        }
        return fail("Update blocked: no compatible approved OCR reference");
    }
    if let Some(p)=o.prepared.as_ref().or(configured.as_ref()){
        if compatible(p,fingerprint){return Ok(Source::Full(p.clone()));}
        return fail("Explicit OCR runtime incomplete or incompatible");
    }
    for p in [cache,release.join("ocr")]{
        if compatible(&p,fingerprint){return Ok(Source::Full(p));}
    }
    fail("Prepare a compatible approved OCR bundle separately; no automatic approval")
}
#[cfg(test)]
mod tests{
    use super::*;
    fn parse(a:&[&str])->Result<Options>{Options::parse(a.iter().map(OsString::from))}
    #[test]fn options_conflict(){assert!(parse(&["-Full","-Update"]).is_err());assert!(parse(&["-PreparedOcrRoot","a"]).is_err());assert!(parse(&["-ApprovalSha256","x"]).is_err());assert!(parse(&["-Full","-Full"]).is_err());assert!(parse(&["-Update","-BaselineZip","a b.zip"]).unwrap().update);}
    #[test]fn selection_full_update_and_explicit_baseline(){
        let s=crate::Scratch::new(&std::env::temp_dir()).unwrap();
        let release=s.0.join("release");fs::create_dir(&release).unwrap();
        let fp="a".repeat(64);
        let root=release.join(format!("ocr-cache-{fp}"));fs::create_dir(&root).unwrap();
        for file in archive::required(){
            let p=root.join(&file);fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(p,if file=="bando-runtime-id.txt"{fp.as_bytes()}else{b"fixture"}).unwrap();
        }
        assert!(matches!(select(&s.0,&release,&fp,&parse(&["-Full","-PreparedOcrRoot",root.to_str().unwrap()]).unwrap()).unwrap(),Source::Full(p) if p==root));
        let stage=s.0.join("stage");fs::create_dir(&stage).unwrap();
        archive::copy_tree(&root,&stage.join("ocr")).unwrap();
        for name in ["BANDO-HUB.exe","build-info.json","ocr-required-id.txt"]{fs::write(stage.join(name),b"fixture").unwrap();}
        let baseline=release.join("BANDO-HUB-v0.8.2-windows-x64.zip");
        archive::write_zip(&stage,&baseline).unwrap();
        for options in [parse(&[]).unwrap(),parse(&["-Update"]).unwrap(),parse(&["-BaselineZip",baseline.to_str().unwrap()]).unwrap()]{
            assert!(matches!(select(&s.0,&release,&fp,&options).unwrap(),Source::Baseline(p) if p==baseline));
        }
        assert!(select(&s.0,&release,&"b".repeat(64),&parse(&["-BaselineZip",baseline.to_str().unwrap()]).unwrap()).is_err());
    }
    #[test]fn names(){assert_eq!(package_name("0.8.2",true,false),"BANDO-HUB-v0.8.2-windows-x64.zip");assert_eq!(package_name("0.8.2",false,true),"BANDO-HUB-v0.8.2-update-x64-image-migration.zip");assert!(!image_name("../a.png"));assert!(image_name("a.png"));}
}
