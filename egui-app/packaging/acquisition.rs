//! Download-only OCR candidate acquisition. No candidate bytes are executed or approved here.
use super::{archive,fail,metadata,python_tools,run,copy_file,Result};
use flate2::read::MultiGzDecoder;
use reqwest::{blocking::Client,redirect::Policy};
use serde_json::{json,Value};
use std::{collections::BTreeSet,fs,io::{self,BufRead,BufReader,Read,Write},path::Path,process::Command,time::Duration};
use url::Url;

const PYTHON_URL:&str="https://www.python.org/ftp/python/3.11.9/python-3.11.9-embed-amd64.zip";
const MODEL_BASE:&str="https://paddle-model-ecology.bj.bcebos.com/paddlex/official_inference_model/paddle3.0.0/";
const MODELS:[&str;2]=["PP-OCRv5_mobile_det","korean_PP-OCRv5_mobile_rec"];
const REQUIRED:[&str;3]=["inference.json","inference.pdiparams","inference.yml"];
const MAX_DOWNLOAD:u64=256*1024*1024;
const MAX_MODEL:u64=128*1024*1024;
const MAX_EXPANDED:u64=512*1024*1024;

fn permitted_url(initial:&Url,next:&Url)->bool{
    next.scheme()=="https"&&next.host_str()==initial.host_str()
        &&next.port_or_known_default()==initial.port_or_known_default()
        &&next.username().is_empty()&&next.password().is_none()
}
fn client()->Result<Client>{
    Ok(Client::builder().timeout(Duration::from_secs(300)).user_agent("BANDO-HUB-OCR-candidate")
        .redirect(Policy::custom(|attempt|{
            if attempt.previous().len()>=5{return attempt.error("Too many candidate redirects");}
            if attempt.previous().first().is_some_and(|initial|permitted_url(initial,attempt.url())){attempt.follow()}
            else{attempt.error("Unexpected candidate download redirect")}
        })).build()?)
}
fn bounded_copy(mut input:impl Read,mut output:impl Write,limit:u64)->Result<u64>{
    let n=io::copy(&mut input.by_ref().take(limit+1),&mut output)?;
    if n==0||n>limit{return fail("Empty or oversized candidate download");}
    output.flush()?;Ok(n)
}
fn download(client:&Client,url:&str,path:&Path)->Result<Value>{
    let expected=Url::parse(url)?;
    if !permitted_url(&expected,&expected){return fail("Invalid candidate URL");}
    let response=client.get(url).send()?.error_for_status()?;
    if !permitted_url(&expected,response.url())||!response.status().is_success(){return fail("Unexpected candidate response");}
    if response.content_length().is_some_and(|n|n>MAX_DOWNLOAD){return fail("Candidate download exceeds size limit");}
    let mut file=fs::OpenOptions::new().write(true).create_new(true).open(path)?;
    let bytes=bounded_copy(response,&mut file,MAX_DOWNLOAD)?;
    file.sync_all()?;drop(file);
    Ok(json!({"url":url,"sha256":archive::hash_file(path)?,"bytes":bytes}))
}
struct Limited<R>{inner:R,remaining:u64}
impl<R:Read> Read for Limited<R>{
    fn read(&mut self,buf:&mut [u8])->io::Result<usize>{
        if buf.is_empty(){return Ok(0);}
        if self.remaining==0{
            let mut extra=[0u8;1];
            return if self.inner.read(&mut extra)?==0{Ok(0)}else{Err(io::Error::other("Expanded model archive exceeds limit"))};
        }
        let n=buf.len().min(self.remaining.min(usize::MAX as u64) as usize);
        let count=self.inner.read(&mut buf[..n])?;self.remaining-=count as u64;Ok(count)
    }
}
fn model_name(path:&str)->Result<Option<&'static str>>{
    if path.starts_with('/')||path.contains('\\')||path.contains(':')||path.split('/').any(|p|p=="..")||path.chars().any(char::is_control){
        return fail("Unsafe model archive path");
    }
    let name=path.trim_end_matches('/').rsplit('/').next().unwrap_or("");
    Ok(REQUIRED.iter().copied().find(|p|*p==name))
}
fn extract_tar(reader:impl Read,dest:&Path)->Result<()>{
    fs::create_dir(dest)?;
    let mut tar=tar::Archive::new(Limited{inner:reader,remaining:MAX_EXPANDED});
    let mut found=BTreeSet::new();
    // Raw headers avoid unbounded GNU/PAX metadata allocation and prevent
    // extended headers from silently overriding a checked path or size.
    for item in tar.entries()?.raw(true){
        let mut entry=item?;
        let kind=entry.header().entry_type();
        if kind.is_gnu_longname()||kind.is_gnu_longlink()||kind.is_pax_global_extensions()||kind.is_pax_local_extensions(){
            return fail("Extended model TAR headers are not supported");
        }
        let bytes=entry.path_bytes();
        let path=std::str::from_utf8(bytes.as_ref())?;
        let Some(name)=model_name(path)? else{continue;};
        let size=entry.size();
        if !kind.is_file()||size==0||size>MAX_MODEL||!found.insert(name){return fail("Invalid or duplicate required model file");}
        let mut out=fs::OpenOptions::new().write(true).create_new(true).open(dest.join(name))?;
        if io::copy(&mut entry,&mut out)?!=size{return fail("Truncated model file");}
        out.flush()?;
    }
    // Finish the bounded stream so gzip trailer validation is not bypassed.
    io::copy(&mut tar.into_inner(),&mut io::sink())?;
    if found.len()!=REQUIRED.len(){return fail("Model archive missing required files");}
    Ok(())
}
fn extract_model(path:&Path,dest:&Path)->Result<()>{
    archive::regular(path)?;
    let mut reader=BufReader::new(fs::File::open(path)?);
    let magic=reader.fill_buf()?;
    if magic.starts_with(&[0x1f,0x8b]){extract_tar(MultiGzDecoder::new(reader),dest)}
    else if magic.starts_with(b"BZh")||magic.starts_with(&[0xfd,0x37,0x7a,0x58,0x5a,0x00]){fail("Expected plain or gzip model TAR")}
    else{extract_tar(reader,dest)}
}
fn write_record(path:&Path,value:&Value)->Result<()>{
    let mut file=fs::OpenOptions::new().write(true).create_new(true).open(path)?;
    serde_json::to_writer_pretty(&mut file,value)?;file.write_all(b"\n")?;file.sync_all()?;Ok(())
}
fn report(manifest:&Path,provenance:&Path)->Result<()>{
    println!("[CANDIDATE ONLY] {}\n[CANDIDATE SHA256] {}\n[SOURCE REVIEW] {}",manifest.display(),archive::hash_file(manifest)?,provenance.display());
    println!("Review provenance and bytes independently. This is NOT an approval.");Ok(())
}
fn candidate_sources()->Vec<String>{
    [PYTHON_URL.to_owned()].into_iter()
        .chain(MODELS.map(|name|format!("{MODEL_BASE}{name}_infer.tar"))).collect()
}
fn verify_source_record(record:&Value,root:&Path,lock_hash:&str,pip:&(String,String))->Result<()>{
    if record["pipWheel"]!=json!({"filename":&pip.0,"sha256":&pip.1,"source":"https://pypi.org/simple"}){
        return fail("Candidate pip wheel pin differs from current auditor lock");
    }
    python_tools::verify_input_pip(root,&pip.1)?;
    if record["status"]!="CANDIDATE_NOT_APPROVED"||record["requirementsSha256"]!=lock_hash||record["wheelSource"]!="https://pypi.org/simple"{
        return fail("Previous candidate belongs to different inputs");
    }
    let expected=candidate_sources();
    let downloads=record["downloads"].as_array().ok_or("Missing candidate download records")?;
    if downloads.len()!=expected.len(){return fail("Unexpected candidate download count");}
    for (i,(row,url)) in downloads.iter().zip(&expected).enumerate(){
        let digest=row["sha256"].as_str().ok_or("Missing download digest")?;
        let bytes=row["bytes"].as_u64().ok_or("Missing download size")?;
        if row["url"].as_str()!=Some(url.as_str())||digest.len()!=64||!digest.bytes().all(|b|b.is_ascii_hexdigit())||bytes==0||bytes>MAX_DOWNLOAD{
            return fail("Invalid candidate download record");
        }
        // Original model TARs are not retained; their recorded digests are
        // provenance claims for independent review, not proof of origin.
        if i==0{
            let path=root.join("python-embed.zip");
            if archive::regular(&path)?.len()!=bytes||!archive::hash_file(&path)?.eq_ignore_ascii_case(digest){
                return fail("Retained download differs from source record");
            }
        }
    }
    let wheels=root.join("wheels");archive::directory(&wheels)?;
    let mut count=0;
    for item in fs::read_dir(wheels)?{
        let item=item?;let name=item.file_name();
        if !name.to_str().is_some_and(|n|n.ends_with(".whl"))||archive::regular(&item.path())?.len()==0{return fail("Invalid candidate wheel file");}
        count+=1;
    }
    if count==0{return fail("Candidate wheelhouse is empty");}
    Ok(())
}
fn resume(root:&Path,manifest:&Path,provenance:&Path,lock_hash:&str,pip:&(String,String))->Result<bool>{
    let present=[root,manifest,provenance].map(|p|fs::symlink_metadata(p).is_ok());
    if !present.iter().any(|v|*v){return Ok(false);}
    if !present.iter().all(|v|*v){return fail("Incomplete previous candidate. Preserve it for review.");}
    archive::regular(provenance)?;
    let record=super::read_json(provenance)?;
    verify_source_record(&record,root,lock_hash,pip)?;
    let review=archive::Inventory::load_inputs(manifest,&archive::hash_file(manifest)?)?;
    review.verify_input_review(root)?;
    if archive::hash_file(&root.join("requirements.lock"))?!=lock_hash{return fail("Candidate requirements differ from current lock");}
    report(manifest,provenance)?;Ok(true)
}
pub fn prepare(repo:&Path,scratch:&Path,root:&Path,manifest:&Path)->Result<()>{
    let provenance=root.with_file_name(format!("{}.sources.json",root.file_name().and_then(|s|s.to_str()).ok_or("Invalid candidate path")?));
    let lock=repo.join("security/ocr/requirements.lock");
    let lock_hash=archive::hash_file(&lock)?;
    metadata::parse_lock(&fs::read_to_string(&lock)?)?;
    let pip=python_tools::pip_spec(repo)?;
    if resume(root,manifest,&provenance,&lock_hash,&pip)?{return Ok(());}
    let tree=scratch.join("inputs");fs::create_dir(&tree)?;
    copy_file(&lock,&tree.join("requirements.lock"))?;
    if archive::hash_file(&tree.join("requirements.lock"))?!=lock_hash{return fail("Requirements changed during candidate preparation");}
    let client=client()?;
    let mut sources=vec![download(&client,PYTHON_URL,&tree.join("python-embed.zip"))?];
    let wheels=tree.join("wheels");fs::create_dir(&wheels)?;
    // Only the independently hash-pinned tooling interpreter runs pip.
    // Downloaded candidate Python, wheelhouse and models never execute here.
    let python=python_tools::prepare(repo,scratch,false)?;
    python_tools::stage_input_pip(scratch,&tree,&pip.1)?;
    run(Command::new(&python).current_dir(scratch).env("PIP_CONFIG_FILE","NUL")
        .args(["-I","-B","-m","pip","--isolated","--disable-pip-version-check","download","--index-url","https://pypi.org/simple","--only-binary=:all:","--require-hashes","--no-cache-dir","--dest"])
        .arg(&wheels).arg("-r").arg(tree.join("requirements.lock")))?;
    let models=tree.join("models");fs::create_dir(&models)?;
    for name in MODELS{
        let tar=scratch.join(format!("{name}.tar"));
        sources.push(download(&client,&format!("{MODEL_BASE}{name}_infer.tar"),&tar)?);
        extract_model(&tar,&models.join(name))?;
    }
    let hashes=archive::tree_hashes(&tree)?;
    let entries=hashes.into_iter().map(|(path,sha256)|json!({"path":path,"sha256":sha256})).collect::<Vec<_>>();
    let review=scratch.join("inputs.candidate.json");
    let source_record=scratch.join("inputs.sources.json");
    write_record(&review,&json!({"schemaVersion":1,"files":entries}))?;
    let source_value=json!({"status":"CANDIDATE_NOT_APPROVED","downloads":sources,"wheelSource":"https://pypi.org/simple","requirementsSha256":lock_hash,"pipWheel":{"filename":&pip.0,"sha256":&pip.1,"source":"https://pypi.org/simple"}});
    verify_source_record(&source_value,&tree,&lock_hash,&pip)?;
    write_record(&source_record,&source_value)?;
    let inventory=archive::Inventory::load_inputs(&review,&archive::hash_file(&review)?)?;
    inventory.verify_input_review(&tree)?;
    if archive::hash_file(&lock)?!=lock_hash||archive::hash_file(&tree.join("requirements.lock"))?!=lock_hash{return fail("Requirements changed during candidate preparation");}
    archive::publish_new_tree(&tree,root)?;
    copy_file(&source_record,&provenance)?;
    copy_file(&review,manifest)?;
    report(manifest,&provenance)
}
#[cfg(test)]
mod tests{
    use super::*;
    use crate::Scratch;
    fn tar_fixture(names:&[&str])->Vec<u8>{
        let mut builder=tar::Builder::new(Vec::new());
        for name in names{
            let mut h=tar::Header::new_gnu();h.set_mode(0o644);h.set_size(1);h.set_entry_type(tar::EntryType::Regular);
            builder.append_data(&mut h,name,&b"x"[..]).unwrap();
        }
        builder.into_inner().unwrap()
    }
    #[test]fn candidate_download_bounds_and_redirects(){
        let u=Url::parse(PYTHON_URL).unwrap();
        for bad in ["http://www.python.org/a","https://other.example/a","https://user@www.python.org/a","https://www.python.org:444/a"]{
            assert!(!permitted_url(&u,&Url::parse(bad).unwrap()));
        }
        assert!(permitted_url(&u,&Url::parse("https://www.python.org/other").unwrap()));
        assert_eq!(bounded_copy(&b"123"[..],Vec::new(),3).unwrap(),3);
        assert!(bounded_copy(&b"1234"[..],Vec::new(),3).is_err());
        assert!(bounded_copy(&b""[..],Vec::new(),3).is_err());
        let mut limited=Limited{inner:&b"1234"[..],remaining:3};
        assert!(io::copy(&mut limited,&mut io::sink()).is_err());
    }
    #[test]fn candidate_model_tar_allowlist_and_duplicates(){
        let s=Scratch::new(&std::env::temp_dir()).unwrap();
        let names=["model/inference.json","model/inference.pdiparams","model/inference.yml","model/ignored.exe"];
        let data=tar_fixture(&names);
        let target=s.0.join("ok");extract_tar(&data[..],&target).unwrap();
        assert_eq!(fs::read_dir(&target).unwrap().count(),3);assert!(!target.join("ignored.exe").exists());
        assert!(extract_tar(&tar_fixture(&names[..2])[..],&s.0.join("missing")).is_err());
        let dup=["model/inference.json","other/inference.json","model/inference.pdiparams","model/inference.yml"];
        assert!(extract_tar(&tar_fixture(&dup)[..],&s.0.join("duplicate")).is_err());
        for path in ["../inference.json","/model/inference.json","model\\inference.json","C:/inference.json"]{assert!(model_name(path).is_err());}
        let gzip=s.0.join("model.tar.gz");
        let mut encoder=flate2::write::GzEncoder::new(fs::File::create(&gzip).unwrap(),flate2::Compression::fast());
        encoder.write_all(&data).unwrap();encoder.finish().unwrap();
        extract_model(&gzip,&s.0.join("gzip")).unwrap();
    }
    #[test]fn complete_candidate_resume_checks_sources_paths_and_bytes(){
        let s=Scratch::new(&std::env::temp_dir()).unwrap();
        let root=s.0.join("inputs");fs::create_dir(&root).unwrap();
        let manifest=s.0.join("manifest.json");let provenance=s.0.join("sources.json");
        let mut names=vec!["python-embed.zip".to_owned(),"pip-wheel.whl".into(),"requirements.lock".into(),"wheels/sample.whl".into()];
        for model in MODELS{for name in REQUIRED{names.push(format!("models/{model}/{name}"));}}
        for name in names{
            let path=root.join(name);fs::create_dir_all(path.parent().unwrap()).unwrap();fs::write(path,b"fixture").unwrap();
        }
        let hash=archive::hash_bytes(b"fixture");
        let entries=archive::tree_hashes(&root).unwrap().into_iter().map(|(path,sha256)|json!({"path":path,"sha256":sha256})).collect::<Vec<_>>();
        write_record(&manifest,&json!({"schemaVersion":1,"files":entries})).unwrap();
        let downloads=candidate_sources().into_iter().map(|url|json!({"url":url,"sha256":hash,"bytes":7})).collect::<Vec<_>>();
        let pip=("pip-26.3-py3-none-any.whl".to_owned(),hash.clone());
        let record=json!({"status":"CANDIDATE_NOT_APPROVED","downloads":downloads,"wheelSource":"https://pypi.org/simple","requirementsSha256":hash,"pipWheel":{"filename":&pip.0,"sha256":&pip.1,"source":"https://pypi.org/simple"}});
        write_record(&provenance,&record).unwrap();
        let before=fs::read(&manifest).unwrap();
        assert!(resume(&root,&manifest,&provenance,&hash,&pip).unwrap());
        assert!(resume(&root,&manifest,&provenance,&"b".repeat(64),&pip).is_err());
        assert_eq!(fs::read(&manifest).unwrap(),before);
        let mut wrong=record.clone();wrong["downloads"][2]["url"]=json!("https://example.invalid/model.tar");
        assert!(verify_source_record(&wrong,&root,&hash,&pip).is_err());
        let mut wrong=record.clone();wrong["downloads"][0]["sha256"]=json!("a".repeat(64));
        assert!(verify_source_record(&wrong,&root,&hash,&pip).is_err());
        let mut wrong=record.clone();wrong["pipWheel"]["sha256"]=json!("a".repeat(64));
        assert!(verify_source_record(&wrong,&root,&hash,&pip).is_err());
        assert!(resume(&root,&manifest,&provenance,&hash,&(pip.0.clone(),"a".repeat(64))).is_err());
        fs::write(root.join("pip-wheel.whl"),b"altered").unwrap();
        assert!(resume(&root,&manifest,&provenance,&hash,&pip).is_err());
        fs::write(root.join("pip-wheel.whl"),b"fixture").unwrap();
        fs::rename(root.join("wheels/sample.whl"),root.join("wheels/temporary.whl")).unwrap();
        fs::rename(root.join("wheels/temporary.whl"),root.join("wheels/SAMPLE.whl")).unwrap();
        assert!(resume(&root,&manifest,&provenance,&hash,&pip).is_err());
        fs::remove_file(root.join("wheels/SAMPLE.whl")).unwrap();
        assert!(resume(&root,&manifest,&provenance,&hash,&pip).is_err());
    }
    #[test]fn candidate_records_are_non_overwriting(){
        let s=Scratch::new(&std::env::temp_dir()).unwrap();
        let root=s.0.join("inputs");let manifest=s.0.join("manifest.json");let provenance=s.0.join("sources.json");
        let pip=("pip.whl".into(),"a".repeat(64));
        assert!(!resume(&root,&manifest,&provenance,"hash",&pip).unwrap());
        write_record(&provenance,&json!({"status":"CANDIDATE_NOT_APPROVED"})).unwrap();
        let old=fs::read(&provenance).unwrap();
        assert!(resume(&root,&manifest,&provenance,"hash",&pip).is_err());
        assert!(write_record(&provenance,&json!({})).is_err());assert_eq!(fs::read(&provenance).unwrap(),old);
    }
}
