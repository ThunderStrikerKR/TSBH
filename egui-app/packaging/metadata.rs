//! Exact hashed lock versus wheel metadata; never import an OCR interpreter.
use super::{Result,fail,archive};
use std::{collections::{BTreeMap,BTreeSet},fs,io::Read,path::Path};
use zip::ZipArchive;
type Inventory=BTreeMap<String,String>;
const ZIP_SITE:&str="ocr/runtime/Lib/site-packages/";
fn normalize(s:&str)->String{
    let mut out=String::new();let mut separator=false;
    for c in s.chars(){
        if matches!(c,'-'|'_'|'.'){if !separator{out.push('-');}separator=true;}
        else{out.push(c.to_ascii_lowercase());separator=false;}
    }
    out
}
pub(crate) fn parse_lock(text:&str)->Result<Inventory>{
    let re=regex::Regex::new(r"^([A-Za-z0-9][A-Za-z0-9_.-]*)==([A-Za-z0-9][A-Za-z0-9_.+-]*)(?:\s+--hash=sha256:[A-Fa-f0-9]{64})+$")?;
    let mut out=Inventory::new();
    for (i,raw) in text.trim_start_matches('\u{feff}').lines().enumerate(){
        let line=raw.trim();if line.is_empty()||line.starts_with('#'){continue;}
        let c=re.captures(line).ok_or_else(||format!("Invalid exact hashed requirement at line {}",i+1))?;
        if out.insert(normalize(&c[1]),c[2].to_owned()).is_some(){return fail("Duplicate locked dependency");}
    }
    if !out.contains_key("paddleocr")||!out.contains_key("paddlepaddle"){return fail("OCR lock requires PaddleOCR and PaddlePaddle");}
    Ok(out)
}
fn metadata(raw:&[u8])->Result<(String,String)>{
    // Only Name and Version are security-relevant. Reject ambiguous/folded
    // values rather than decoding or rewriting them. Other metadata fields
    // can contain UTF-8 descriptions and RFC822 continuations.
    static NAME:std::sync::OnceLock<regex::Regex>=std::sync::OnceLock::new();
    static VERSION:std::sync::OnceLock<regex::Regex>=std::sync::OnceLock::new();
    let name_re=NAME.get_or_init(||regex::Regex::new(r"^[A-Za-z0-9][A-Za-z0-9_.-]*$").expect("constant regex"));
    let version_re=VERSION.get_or_init(||regex::Regex::new(r"^[A-Za-z0-9][A-Za-z0-9_.+-]*$").expect("constant regex"));
    let mut name=None;let mut version=None;let mut protected=false;let mut any=false;
    for line in raw.split(|b|*b==b'\n'){
        let line=line.strip_suffix(b"\r").unwrap_or(line);
        if line.is_empty(){break;}
        if matches!(line.first(),Some(b' '|b'\t')){
            if !any||protected{return fail("Folded or ambiguous dependency identity");}
            continue;
        }
        let pos=line.iter().position(|b|*b==b':').ok_or("Invalid wheel metadata header")?;
        let field=&line[..pos];
        if field.is_empty()||!field.iter().all(|b|b.is_ascii_graphic()&&*b!=b':'){return fail("Invalid metadata header name");}
        any=true;protected=field.eq_ignore_ascii_case(b"Name")||field.eq_ignore_ascii_case(b"Version");
        if !protected{continue;}
        let value=std::str::from_utf8(&line[pos+1..])?.trim_start_matches([' ','\t']);
        if field.eq_ignore_ascii_case(b"Name"){
            if name.is_some()||!name_re.is_match(value){return fail("Invalid or duplicate wheel Name");}
            name=Some(normalize(value));
        }else{
            if version.is_some()||!version_re.is_match(value){return fail("Invalid or duplicate wheel Version");}
            version=Some(value.to_owned());
        }
    }
    Ok((name.ok_or("Missing wheel Name")?,version.ok_or("Missing wheel Version")?))
}
fn insert(out:&mut Inventory,raw:&[u8])->Result<()>{
    let (name,version)=metadata(raw)?;
    if out.insert(name,version).is_some(){return fail("Duplicate installed dependency");}Ok(())
}
fn compare(expected:&Inventory,found:&Inventory)->Result<()>{
    if expected!=found{
        let missing=expected.keys().filter(|k|!found.contains_key(*k)).collect::<Vec<_>>();
        let extra=found.keys().filter(|k|!expected.contains_key(*k)).collect::<Vec<_>>();
        let versions=expected.iter().filter_map(|(k,v)|found.get(k).filter(|f|*f!=v).map(|_|k)).collect::<Vec<_>>();
        return fail(format!("OCR dependency inventory mismatch: missing={missing:?}, extra={extra:?}, versions={versions:?}"));
    }Ok(())
}
fn read_metadata(mut input:impl Read)->Result<Vec<u8>>{
    // A generous bound prevents malformed metadata from exhausting memory.
    const LIMIT:u64=16*1024*1024;
    let mut bytes=Vec::new();input.by_ref().take(LIMIT+1).read_to_end(&mut bytes)?;
    if bytes.len() as u64>LIMIT{return fail("Wheel metadata too large");}Ok(bytes)
}
fn tree_inventory_checked(site:&Path,mut check:impl FnMut(&str,&[u8])->Result<()>)->Result<Inventory>{
    archive::directory(site)?;let mut out=Inventory::new();
    for entry in fs::read_dir(site)?{
        let e=entry?;let path=e.path();let name=e.file_name().to_string_lossy().to_ascii_lowercase();
        if name.ends_with(".egg-info"){return fail("Legacy egg metadata not permitted");}
        if name.ends_with(".dist-info"){
            archive::directory(&path)?;
            let p=path.join("METADATA");archive::regular(&p)?;
            let bytes=read_metadata(fs::File::open(p)?)?;
            let folder=e.file_name();
            let folder=folder.to_str().ok_or("Non-Unicode wheel directory")?;
            check(&format!("runtime/Lib/site-packages/{folder}/METADATA"),&bytes)?;
            insert(&mut out,&bytes)?;
        }
    }Ok(out)
}
fn tree_inventory(site:&Path)->Result<Inventory>{tree_inventory_checked(site,|_,_|Ok(()))}
fn zip_inventory_checked(path:&Path,mut check:impl FnMut(&str,&[u8])->Result<()>)->Result<Inventory>{
    archive::regular(path)?;let mut zip=ZipArchive::new(fs::File::open(path)?)?;
    let mut folders=BTreeSet::new();let mut processed=BTreeSet::new();let mut out=Inventory::new();
    for i in 0..zip.len(){
        let mut e=zip.by_index(i)?;
        let name=e.name()?.into_owned();
        // Windows treats directory spelling case-insensitively. Refuse
        // noncanonical spellings rather than silently omit installed metadata.
        if name.to_ascii_lowercase().starts_with(&ZIP_SITE.to_ascii_lowercase())&&!name.starts_with(ZIP_SITE){
            return fail("Noncanonical OCR site-packages ZIP path");
        }
        let Some(relative)=name.strip_prefix(ZIP_SITE)else{continue;};
        let mut parts=relative.split('/');
        let folder=parts.next().unwrap_or("");let lower=folder.to_ascii_lowercase();
        if lower.ends_with(".egg-info"){return fail("Legacy egg metadata not permitted");}
        if !lower.ends_with(".dist-info"){continue;}
        folders.insert(folder.to_owned());
        let leaf=parts.next();
        if leaf.is_some_and(|v|v.eq_ignore_ascii_case("METADATA")&&v!="METADATA"){
            return fail("Noncanonical wheel METADATA filename");
        }
        if leaf==Some("METADATA")&&parts.next().is_none(){
            if e.is_dir()||!processed.insert(folder.to_owned()){return fail("Duplicate or invalid ZIP wheel metadata");}
            let bytes=read_metadata(&mut e)?;
            check(&format!("runtime/Lib/site-packages/{folder}/METADATA"),&bytes)?;
            insert(&mut out,&bytes)?;
        }
    }
    if folders!=processed{return fail("Missing ZIP wheel metadata");}Ok(out)
}
pub fn verify_tree(lock:&Path,root:&Path)->Result<()>{
    compare(&parse_lock(&fs::read_to_string(lock)?)?,&tree_inventory(&root.join("runtime/Lib/site-packages"))?)
}
pub fn verify_approved_tree(lock:&Path,root:&Path,approved:&archive::Inventory)->Result<()>{
    compare(&parse_lock(&fs::read_to_string(lock)?)?,&tree_inventory_checked(&root.join("runtime/Lib/site-packages"),|name,bytes|approved.verify_file_bytes(name,bytes))?)
}
pub fn verify_zip(lock:&Path,zip:&Path,approved:&archive::Inventory)->Result<()>{
    compare(&parse_lock(&fs::read_to_string(lock)?)?,&zip_inventory_checked(zip,|name,bytes|approved.verify_file_bytes(name,bytes))?)
}
#[cfg(test)]
fn zip_inventory(path:&Path)->Result<Inventory>{zip_inventory_checked(path,|_,_|Ok(()))}
#[cfg(test)]
mod tests{
    use super::*;use std::io::Write;
    fn fixture()->(crate::Scratch,Inventory){
        let s=crate::Scratch::new(&std::env::temp_dir()).unwrap();
        let root=s.0.join("ocr/runtime/Lib/site-packages");fs::create_dir_all(&root).unwrap();
        let expected=parse_lock(&format!("PaddleOCR==3.2.0 --hash=sha256:{}\nPaddlePaddle==3.2.0 --hash=sha256:{}\n","a".repeat(64),"b".repeat(64))).unwrap();
        for (n,v) in &expected{
            let dir=root.join(format!("{n}-{v}.dist-info"));fs::create_dir(&dir).unwrap();
            fs::write(dir.join("METADATA"),format!("Metadata-Version: 2.1\r\nName: {n}\r\nVersion: {v}\r\nSummary: test\r\n\r\nbody\r\n")).unwrap();
        }(s,expected)
    }
    #[test]fn exact_inventory_tree_and_zip(){
        let (s,expected)=fixture();let site=s.0.join("ocr/runtime/Lib/site-packages");
        compare(&expected,&tree_inventory(&site).unwrap()).unwrap();
        let zip=s.0.join("test.zip");
        let mut w=zip::ZipWriter::new(fs::File::create(&zip).unwrap());
        for (n,v) in &expected{
            let relative=format!("{n}-{v}.dist-info/METADATA");
            w.start_file(format!("{ZIP_SITE}{relative}"),zip::write::SimpleFileOptions::default()).unwrap();
            w.write_all(&fs::read(site.join(relative)).unwrap()).unwrap();
        }w.finish().unwrap();
        compare(&expected,&zip_inventory(&zip).unwrap()).unwrap();
        let mut wrong=expected.clone();wrong.remove("paddleocr");assert!(compare(&expected,&wrong).is_err());
        wrong=expected.clone();wrong.insert("unexpected".into(),"1".into());assert!(compare(&expected,&wrong).is_err());
        wrong=expected.clone();wrong.insert("paddleocr".into(),"0".into());assert!(compare(&expected,&wrong).is_err());
    }
    #[test]fn invalid_headers_and_lock(){
        for raw in [&b"Name: paddleocr\nName: paddlepaddle\nVersion: 1\n\n"[..],b"Name: paddleocr\n Version: 1\n\n",b"Name: paddleocr\nVersion: 1\n 2\n\n",b"Name: paddleocr\n\nVersion: 1\n"]{assert!(metadata(raw).is_err());}
        assert!(parse_lock("paddleocr==1").is_err());
        assert_eq!(metadata(b"nAmE: Foo_Bar\nVERSION: 1.2\n\n").unwrap(),("foo-bar".into(),"1.2".into()));
    }
    #[test]fn early_metadata_must_match_independent_approved_bytes(){
        let (s,_)=fixture();let root=s.0.join("ocr");
        for name in archive::required(){
            let p=root.join(name);fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(p,b"synthetic").unwrap();
        }
        let entries=archive::tree_hashes(&root).unwrap().into_iter().map(|(path,sha256)|serde_json::json!({"path":path,"sha256":sha256})).collect::<Vec<_>>();
        let manifest=s.0.join("approval.json");crate::write_json(&manifest,&serde_json::json!({"schemaVersion":1,"files":entries})).unwrap();
        let approved=archive::Inventory::load(&manifest,&archive::hash_file(&manifest).unwrap()).unwrap();
        let site=root.join("runtime/Lib/site-packages");
        assert!(tree_inventory_checked(&site,|name,bytes|approved.verify_file_bytes(name,bytes)).is_ok());
        // Same package/version, different bytes: metadata equality alone is not approval.
        fs::write(site.join("paddleocr-3.2.0.dist-info/METADATA"),b"Name: paddleocr\nVersion: 3.2.0\n\nchanged").unwrap();
        assert!(tree_inventory(&site).is_ok());
        assert!(tree_inventory_checked(&site,|name,bytes|approved.verify_file_bytes(name,bytes)).is_err());
    }
    #[test]fn case_variant_zip_metadata_cannot_be_ignored(){
        let s=crate::Scratch::new(&std::env::temp_dir()).unwrap();
        let zip=s.0.join("case.zip");
        let mut w=zip::ZipWriter::new(fs::File::create(&zip).unwrap());
        w.start_file("ocr/runtime/lib/site-packages/unexpected.egg-info/PKG-INFO",zip::write::SimpleFileOptions::default()).unwrap();
        w.write_all(b"Name: unexpected").unwrap();w.finish().unwrap();
        assert!(zip_inventory(&zip).is_err());
    }
    #[test]fn python_metadata_parity(){
        let (s,expected)=fixture();let site=s.0.join("ocr/runtime/Lib/site-packages");
        let lock=s.0.join("requirements.lock");
        fs::write(&lock,format!("PaddleOCR==3.2.0 --hash=sha256:{}\nPaddlePaddle==3.2.0 --hash=sha256:{}\n","a".repeat(64),"b".repeat(64))).unwrap();
        let python=std::env::var_os("BANDO_METADATA_PARITY_PYTHON");
        let script=std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/validate-ocr-audit-lock.py");
        for (name,raw,valid) in [
            ("canonical",b"Metadata-Version: 2.1\r\nName: PaddleOCR\r\nVersion: 3.2.0\r\nSummary: Example\r\n continuation\r\n\r\nbody".as_slice(),true),
            ("wrong",b"Name: paddleocr\nVersion: 0\n\n",false),
            ("duplicate",b"Name: paddleocr\nName: paddleocr\nVersion: 3.2.0\n\n",false),
            ("missing",b"Name: paddleocr\n\n",false),
        ]{
            fs::write(site.join("paddleocr-3.2.0.dist-info/METADATA"),raw).unwrap();
            let native=tree_inventory(&site).and_then(|found|compare(&expected,&found)).is_ok();
            assert_eq!(native,valid,"{name}");
            let zip=s.0.join(format!("{name}.zip"));
            let mut w=zip::ZipWriter::new(fs::File::create(&zip).unwrap());
            for (n,v) in &expected{
                let p=format!("{n}-{v}.dist-info/METADATA");
                w.start_file(format!("{ZIP_SITE}{p}"),zip::write::SimpleFileOptions::default()).unwrap();
                w.write_all(&fs::read(site.join(p)).unwrap()).unwrap();
            }w.finish().unwrap();
            assert_eq!(zip_inventory(&zip).and_then(|found|compare(&expected,&found)).is_ok(),valid,"{name} zip");
            if let Some(python)=&python{
                for (flag,path) in [("--site-packages",&site),("--baseline-zip",&zip)]{
                    let legacy=std::process::Command::new(python).arg("-I").arg(&script).arg(&lock).arg(flag).arg(path).status().unwrap().success();
                    assert_eq!(legacy,native,"{name} {flag}");
                }
            }
        }
        if python.is_some(){println!("PACKAGER-METADATA-PARITY: Python and Rust agree on eight fixture paths");}
    }
    #[test]fn missing_metadata_and_egg_rejected(){
        let (s,_)=fixture();let site=s.0.join("ocr/runtime/Lib/site-packages");
        fs::create_dir(site.join("old.egg-info")).unwrap();assert!(tree_inventory(&site).is_err());
        fs::remove_dir(site.join("old.egg-info")).unwrap();
        fs::remove_file(site.join("paddleocr-3.2.0.dist-info/METADATA")).unwrap();assert!(tree_inventory(&site).is_err());
    }
}
