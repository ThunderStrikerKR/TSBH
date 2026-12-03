use super::{Result,fail,run,capture,policy::Options,python_tools};
use serde_json::Value;
use std::{env,path::{Path,PathBuf},process::Command,time::Duration};
/// Read current-user environment settings without invoking PowerShell.
/// Do not mutate registry or process configuration.
#[cfg(windows)]
fn user_value(name:&str)->Result<Option<String>>{
    use std::ffi::c_void;
    use windows_sys::Win32::System::Registry::{RegGetValueW,HKEY_CURRENT_USER,RRF_RT_REG_SZ,RRF_RT_REG_EXPAND_SZ};
    let wide=|s:&str|s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let key=wide("Environment");let value=wide(name);
    let flags=RRF_RT_REG_SZ|RRF_RT_REG_EXPAND_SZ;
    let mut size=0u32;
    let status=unsafe{RegGetValueW(HKEY_CURRENT_USER,key.as_ptr(),value.as_ptr(),flags,std::ptr::null_mut(),std::ptr::null_mut(),&mut size)};
    if matches!(status,2|3){return Ok(None);}
    if status!=0{return Err(std::io::Error::from_raw_os_error(status as i32).into());}
    if size==0{return Ok(None);}
    if size>65536||size%2!=0{return fail("Invalid user environment value size");}
    let mut data=vec![0u16;size as usize/2];
    let status=unsafe{RegGetValueW(HKEY_CURRENT_USER,key.as_ptr(),value.as_ptr(),flags,std::ptr::null_mut(),data.as_mut_ptr().cast::<c_void>(),&mut size)};
    if status!=0{return Err(std::io::Error::from_raw_os_error(status as i32).into());}
    if size%2!=0||size as usize/2>data.len(){return fail("Invalid user environment value");}
    data.truncate(size as usize/2);
    while data.last()==Some(&0){data.pop();}
    if data.contains(&0){return fail("Embedded NUL in user environment");}
    let text=String::from_utf16(&data)?;
    Ok((!text.is_empty()).then_some(text))
}
#[cfg(not(windows))]
fn user_value(_name:&str)->Result<Option<String>>{Ok(None)}
fn process_value(name:&str)->Result<Option<String>>{
    match env::var(name){
        Ok(v)=>Ok((!v.is_empty()).then_some(v)),
        Err(env::VarError::NotPresent)=>Ok(None),
        Err(env::VarError::NotUnicode(_))=>fail("Non-Unicode packaging environment value"),
    }
}
pub fn env_value(name:&str)->Result<Option<String>>{
    if let Some(v)=process_value(name)?{return Ok(Some(v));}
    user_value(name)
}
fn resolve_scope(process:Vec<Option<String>>,user:impl FnOnce()->Result<Vec<Option<String>>>)->Result<Vec<String>>{
    let count=process.len();
    let values=if process.iter().any(Option::is_some){process}else{user()?};
    if values.len()!=count{return fail("Incomplete independent approval configuration");}
    values.into_iter().collect::<Option<Vec<_>>>().ok_or_else(||"Incomplete independent approval configuration; do not mix scopes".into())
}
pub fn scoped_values(names:&[&str])->Result<Vec<String>>{
    let process=names.iter().map(|name|process_value(name)).collect::<Result<Vec<_>>>()?;
    resolve_scope(process,||names.iter().map(|name|user_value(name)).collect::<Result<Vec<_>>>())
}
pub fn approval(o:&Options)->Result<(PathBuf,String)>{
    if let (Some(p),Some(d))=(&o.approval,&o.digest){return Ok((p.clone(),d.clone()));}
    let values=scoped_values(&["BANDO_OCR_APPROVAL_MANIFEST","BANDO_OCR_APPROVAL_SHA256"])?;
    Ok((PathBuf::from(&values[0]),values[1].clone()))
}
fn git(repo:&Path,args:&[&str])->Result<String>{capture(Command::new("git").current_dir(repo).args(args))}
pub fn same_checkout(repo:&Path,commit:&str)->Result<()>{
    if git(repo,&["rev-parse","HEAD"])?!=commit||!git(repo,&["status","--porcelain","--untracked-files=normal"])?.is_empty(){return fail("Release checkout changed or dirty");}Ok(())
}
pub fn source_checkout(repo:&Path)->Result<String>{
    let commit=git(repo,&["rev-parse","HEAD"])?;
    if commit.len()!=40||!commit.bytes().all(|c|c.is_ascii_hexdigit()){return fail("Invalid Git commit");}
    same_checkout(repo,&commit)?;
    git(repo,&["ls-files","--error-unmatch","egui-app/Cargo.lock","egui-app/packaging/Cargo.lock","crates/bando-data-access/Cargo.lock","security/auditor/win32-requirements.lock","security/ocr/requirements.lock"])?;
    Ok(commit)
}
pub fn source_ci(repo:&Path,commit:&str)->Result<()>{
    same_checkout(repo,commit)?;
    let client=reqwest::blocking::Client::builder().timeout(Duration::from_secs(60)).user_agent("BANDO-HUB-packager").redirect(reqwest::redirect::Policy::none()).build()?;
    let api="https://api.github.com/repos/ThunderStrikerKR/TSBH";
    let get=|url:&str|->Result<Value>{Ok(client.get(url).header("Accept","application/vnd.github+json").send()?.error_for_status()?.json()?)};
    let runs=get(&format!("{api}/actions/runs?head_sha={commit}&per_page=100"))?;
    let mut pending=Vec::new();
    for (path,jobs) in [
        (".github/workflows/security-gitleaks.yml",&["history"][..]),
        (".github/workflows/security-dependency-audit.yml",&["rust (egui-app)","rust (crates/bando-data-access)","rust (egui-app/packaging)","python","xlsx-resource"][..])
    ]{
        let run=select_run(&runs,commit,path)?;
        let id=run["id"].as_u64().ok_or("Invalid CI run ID")?;
        pending.push((id,run["run_attempt"].as_u64().ok_or("Missing run attempt")?,jobs));
    }
    std::thread::scope(|scope|->Result<()>{
        let handles=pending.into_iter().map(|(id,attempt,jobs)|{
            let get=&get;
            scope.spawn(move ||->std::result::Result<u64,String>{
                let list=get(&format!("{api}/actions/runs/{id}/jobs?per_page=100")).map_err(|e|e.to_string())?;
                verify_jobs(&list,commit,attempt,jobs).map_err(|e|e.to_string())?;
                Ok(id)
            })
        }).collect::<Vec<_>>();
        for handle in handles{
            let id=handle.join().map_err(|_|"CI job query panicked")?.map_err(std::io::Error::other)?;
            println!("[SECURITY] Verified source CI: {id}");
        }
        Ok(())
    })
}
fn page<'a>(v:&'a Value,key:&str)->Result<&'a Vec<Value>>{
    let list=v[key].as_array().ok_or("Missing CI list")?;
    if v["total_count"].as_u64()!=Some(list.len() as u64)||list.len()>100{return fail("Incomplete CI evidence");}Ok(list)
}
fn select_run<'a>(v:&'a Value,sha:&str,path:&str)->Result<&'a Value>{
    let r=page(v,"workflow_runs")?.iter().filter(|x|x["path"]==path&&x["head_sha"]==sha&&x["head_repository"]["full_name"]=="ThunderStrikerKR/TSBH"&&matches!(x["event"].as_str(),Some("push"|"workflow_dispatch"))).max_by_key(|x|x["id"].as_u64().unwrap_or(0)).ok_or("Required source CI not found")?;
    if r["status"]!="completed"||r["conclusion"]!="success"{return fail(format!("Required CI did not pass: {path}"));}
    Ok(r)
}
fn verify_jobs(v:&Value,sha:&str,attempt:u64,names:&[&str])->Result<()>{
    let jobs=page(v,"jobs")?;
    for name in names{
        if jobs.iter().filter(|j|j["name"]==*name&&j["head_sha"]==sha&&j["run_attempt"]==attempt&&j["status"]=="completed"&&j["conclusion"]=="success").count()!=1{return fail(format!("Required CI job did not pass: {name}"));}
    }
    Ok(())
}
pub fn full_dependency_audit(repo:&Path,scratch:&Path,source:&Path)->Result<()>{
    let python=python_tools::prepare(repo,scratch,true)?;
    // Preserve the independent Python metadata check for full archives
    // alongside the native check and the hash-locked auditor.
    let site=source.join("runtime/Lib/site-packages");
    run(Command::new(&python).current_dir(scratch).args(["-I","-B"])
        .arg(repo.join("scripts/validate-ocr-audit-lock.py"))
        .arg(repo.join("security/ocr/requirements.lock")).arg("--site-packages").arg(&site))?;
    let cache=repo.join("release/packaging-tools/auditor-wheel-cache");
    std::fs::create_dir_all(&cache)?;super::archive::directory(&cache)?;
    run(Command::new(&python).current_dir(scratch).args(["-I","-B"])
        .arg(repo.join("scripts/run-locked-auditor.py")).arg("--site-packages").arg(&site).arg("--wheel-cache").arg(&cache))
}
#[cfg(test)]
mod tests{
    use super::*;use serde_json::json;
    #[test]fn source_ci_rejects_stale_or_failed_latest(){
        let run=|id,status:&str,sha:&str|json!({"id":id,"path":"p","head_sha":sha,"head_repository":{"full_name":"ThunderStrikerKR/TSBH"},"event":"push","status":"completed","conclusion":status});
        assert!(select_run(&json!({"total_count":2,"workflow_runs":[run(1,"success","a"),run(2,"failure","a")]}),"a","p").is_err());
        assert!(select_run(&json!({"total_count":1,"workflow_runs":[run(1,"success","b")]}),"a","p").is_err());
        assert!(select_run(&json!({"total_count":1,"workflow_runs":[run(1,"success","a")]}),"a","p").is_ok());
    }
    #[test]fn approval_scope_is_atomic_and_lazy(){
        let pair=||Ok(vec![Some("user-path".into()),Some("user-hash".into())]);
        assert_eq!(resolve_scope(vec![None,None],pair).unwrap(),vec!["user-path","user-hash"]);
        assert_eq!(resolve_scope(vec![Some("process-path".into()),Some("process-hash".into())],||panic!("user lookup not needed")).unwrap(),vec!["process-path","process-hash"]);
        assert!(resolve_scope(vec![Some("process-path".into()),None],||panic!("must not mix scopes")).is_err());
        assert!(resolve_scope(vec![None,None],||Ok(vec![None,Some("user-hash".into())])).is_err());
    }
    #[cfg(windows)]
    #[test]fn missing_user_registry_value_is_not_an_error(){
        let name=format!("BANDO_PACKAGING_SYNTHETIC_MISSING_{}",uuid::Uuid::new_v4().simple());
        assert!(user_value(&name).unwrap().is_none());
    }
    #[test]fn jobs_reject_wrong_attempt(){
        let j=json!({"total_count":1,"jobs":[{"name":"history","head_sha":"a","run_attempt":1,"status":"completed","conclusion":"success"}]});
        assert!(verify_jobs(&j,"a",1,&["history"]).is_ok());assert!(verify_jobs(&j,"a",2,&["history"]).is_err());
    }
}
