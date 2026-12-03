//! Hash-pinned, isolated CPython bootstrap. No installed Python, shell or PATH mutation.
use super::{Result,fail,archive,copy_file,run};
use std::{fs,io,path::{Path,PathBuf},process::Command,time::Duration};
use reqwest::blocking::Client;
const PYTHON_NAME:&str="python-3.11.9-embed-amd64.zip";
const PYTHON_HASH:&str="009d6bf7e3b2ddca3d784fa09f90fe54336d5b60f0e0f305c37f400bf83cfd3b";
const SOURCE_NAME:&str="Python-3.11.9.tar.xz";
const SOURCE_HASH:&str="9b1e896523fc510691126c864406d9360a3d1e986acbda59cda57b5abda45b87";
const BASE:&str="https://www.python.org/ftp/python/3.11.9/";
fn verified(path:&Path,digest:&str)->Result<()>{
    if !archive::hash_file(path)?.eq_ignore_ascii_case(digest){return fail("Trusted packaging-tool SHA256 mismatch");}Ok(())
}
fn client()->Result<Client>{
    Ok(Client::builder().timeout(Duration::from_secs(300)).user_agent("BANDO-HUB-packager")
        .redirect(reqwest::redirect::Policy::none()).build()?)
}
fn pip_pin(lock:&str)->Result<(String,String)>{
    let re=regex::Regex::new(r"^pip==([A-Za-z0-9.]+) --hash=sha256:([a-f0-9]{64})$")?;
    let pins=lock.lines().filter_map(|l|re.captures(l)).collect::<Vec<_>>();
    if pins.len()!=1{return fail("Exactly one committed pip wheel pin required");}
    Ok((pins[0][1].to_owned(),pins[0][2].to_owned()))
}
pub fn pip_spec(repo:&Path)->Result<(String,String)>{
    let (version,digest)=pip_pin(&fs::read_to_string(repo.join("security/auditor/win32-requirements.lock"))?)?;
    Ok((format!("pip-{version}-py3-none-any.whl"),digest))
}
pub const PIP_INPUT:&str="pip-wheel.whl";
pub const RUN_OFFLINE_PIP:&str="import sys,runpy; sys.path.insert(0,sys.argv.pop(1)); runpy.run_module('pip',run_name='__main__')";
pub fn verify_input_pip(root:&Path,digest:&str)->Result<()>{verified(&root.join(PIP_INPUT),digest)}
pub fn stage_input_pip(scratch:&Path,root:&Path,digest:&str)->Result<()>{
    let source=scratch.join("tools/pip.zip");verified(&source,digest)?;
    copy_file(&source,&root.join(PIP_INPUT))?;
    verify_input_pip(root,digest)
}
fn pip_url(metadata:&serde_json::Value,name:&str,digest:&str)->Result<String>{
    let items=metadata["urls"].as_array().ok_or("Missing PyPI metadata")?;
    let matches=items.iter().filter(|v|v["filename"]==name&&v["digests"]["sha256"]==digest).collect::<Vec<_>>();
    if matches.len()!=1{return fail("Pinned pip wheel not found exactly once");}
    let url=matches[0]["url"].as_str().ok_or("Missing wheel URL")?;
    let parsed=url::Url::parse(url)?;
    if parsed.scheme()!="https"||parsed.host_str()!=Some("files.pythonhosted.org")||!parsed.username().is_empty()
        ||parsed.password().is_some()||parsed.query().is_some()||parsed.fragment().is_some()||parsed.port().is_some(){
        return fail("Unexpected pip download URL");
    }
    Ok(url.to_owned())
}
fn cache_download(client:&Client,cache:&Path,name:&str,url:&str,digest:&str)->Result<PathBuf>{
    if !archive::safe_relative(name)||name.contains('/'){return fail("Unsafe download name");}
    let dest=cache.join(name);
    if fs::symlink_metadata(&dest).is_ok(){verified(&dest,digest)?;return Ok(dest);}
    let temp=super::Scratch::new(cache)?;
    let part=temp.0.join("download.part");
    let mut response=client.get(url).send()?.error_for_status()?;
    // Bound storage even if the remote omits Content-Length.
    const MAX:u64=256*1024*1024;
    if response.content_length().is_some_and(|n|n>MAX){return fail("Packaging download exceeds limit");}
    let mut file=fs::OpenOptions::new().write(true).create_new(true).open(&part)?;
    use std::io::Read;
    let written=io::copy(&mut response.by_ref().take(MAX+1),&mut file)?;
    if written>MAX{return fail("Packaging download exceeds limit");}
    file.sync_all()?;drop(file);verified(&part,digest)?;
    // Publish without overwriting a competing cache entry.
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        let wide=|p:&Path|p.as_os_str().encode_wide().chain([0]).collect::<Vec<u16>>();
        let (src,dst)=(wide(&part),wide(&dest));
        if unsafe{windows_sys::Win32::Storage::FileSystem::MoveFileW(src.as_ptr(),dst.as_ptr())}==0{
            let error=io::Error::last_os_error();
            if !dest.exists(){return Err(error.into());}
        }
    }
    #[cfg(not(windows))]
    if let Err(error)=fs::hard_link(&part,&dest){if !dest.exists(){return Err(error.into());}}
    verified(&dest,digest)?;Ok(dest)
}
fn private_copy(source:&Path,work:&Path,name:&str,digest:&str)->Result<PathBuf>{
    let path=work.join(name);copy_file(source,&path)?;verified(&path,digest)?;Ok(path)
}
const RESTORE_VENV:&str=r#"
import pathlib
import sys
import tarfile
destination = pathlib.Path(sys.executable).parent / "venv"
destination.mkdir(exist_ok=False)
with tarfile.open(sys.argv[1], "r:xz") as archive:
    member = archive.getmember("Python-3.11.9/Lib/venv/__init__.py")
    if not member.isfile() or not 0 < member.size < 1024 * 1024:
        raise RuntimeError("Invalid standard library venv source")
    with archive.extractfile(member) as source:
        data = source.read(member.size + 1)
    if len(data) != member.size:
        raise RuntimeError("Truncated standard library venv source")
    (destination / "__init__.py").write_bytes(data)
"#;
pub fn prepare(repo:&Path,scratch:&Path,for_audit:bool)->Result<PathBuf>{
    archive::directory(scratch)?;
    let cache=repo.join("release/packaging-tools");
    fs::create_dir_all(&cache)?;archive::directory(&cache)?;
    let work=scratch.join("tools");fs::create_dir(&work)?;
    let client=client()?;
    let archive=cache_download(&client,&cache,PYTHON_NAME,&format!("{BASE}{PYTHON_NAME}"),PYTHON_HASH)?;
    let (version,digest)=pip_pin(&fs::read_to_string(repo.join("security/auditor/win32-requirements.lock"))?)?;
    let name=format!("pip-{version}-py3-none-any.whl");
    let cached=cache.join(&name);
    let wheel=if fs::symlink_metadata(&cached).is_ok(){verified(&cached,&digest)?;cached}else{
        let meta:serde_json::Value=client.get(format!("https://pypi.org/pypi/pip/{version}/json")).send()?.error_for_status()?.json()?;
        cache_download(&client,&cache,&name,&pip_url(&meta,&name,&digest)?,&digest)?
    };
    let verified_archive=private_copy(&archive,&work,"python.zip",PYTHON_HASH)?;
    let verified_wheel=private_copy(&wheel,&work,"pip.zip",&digest)?;
    let runtime=work.join("python");
    archive::extract(&verified_archive,&runtime)?;
    fs::create_dir_all(runtime.join("Lib"))?;
    archive::extract(&verified_wheel,&runtime.join("Lib/site-packages"))?;
    fs::write(runtime.join("python311._pth"),"python311.zip\r\n.\r\nLib\\site-packages\r\n")?;
    let python=runtime.join("python.exe");archive::regular(&python)?;
    run(Command::new(&python).current_dir(&work).args(["-I","-B","-c","import sys,struct; assert sys.version_info[:3]==(3,11,9) and struct.calcsize('P')==8"]))?;
    run(Command::new(&python).current_dir(&work).args(["-I","-B","-m","pip","--version"]))?;
    if for_audit{
        let src=cache_download(&client,&cache,SOURCE_NAME,&format!("{BASE}{SOURCE_NAME}"),SOURCE_HASH)?;
        let verified=private_copy(&src,&work,SOURCE_NAME,SOURCE_HASH)?;
        run(Command::new(&python).current_dir(&work).args(["-I","-B","-c",RESTORE_VENV]).arg(&verified))?;
        run(Command::new(&python).current_dir(&work).args(["-I","-B","-c","from venv import EnvBuilder; assert callable(EnvBuilder)"]))?;
    }
    Ok(python)
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn exact_pip_pin(){
        let line=format!("pip==26.3 --hash=sha256:{}","a".repeat(64));
        assert_eq!(pip_pin(&line).unwrap(),("26.3".into(),"a".repeat(64)));
        assert!(pip_pin("pip>=26").is_err());assert!(pip_pin(&format!("{line}\n{line}")).is_err());
    }
    #[test]fn wheel_source_must_match_pin_and_host(){
        let metadata=|u:&str|serde_json::json!({"urls":[{"filename":"pip.whl","digests":{"sha256":"hash"},"url":u}]});
        assert!(pip_url(&metadata("https://files.pythonhosted.org/a/pip.whl"),"pip.whl","hash").is_ok());
        for u in ["http://files.pythonhosted.org/a","https://other.example/a","https://files.pythonhosted.org/a?x=y","https://user@files.pythonhosted.org/a"]{
            assert!(pip_url(&metadata(u),"pip.whl","hash").is_err());
        }
        assert!(pip_url(&metadata("https://files.pythonhosted.org/a"),"pip.whl","wrong").is_err());
    }
    #[test]fn cached_bytes_are_rechecked_before_private_copy(){
        let s=super::super::Scratch::new(&std::env::temp_dir()).unwrap();
        let path=s.0.join("original");fs::write(&path,b"trusted").unwrap();
        let hash=archive::hash_bytes(b"trusted");
        assert!(private_copy(&path,&s.0,"verified",&hash).is_ok());
        fs::write(&path,b"modified").unwrap();assert!(private_copy(&path,&s.0,"bad",&hash).is_err());
    }
}
