use super::{Result,fail,run,capture,policy::Options,archive};
use serde_json::Value;
use std::{env,path::{Path,PathBuf},process::Command,time::Duration};
pub fn env_value(repo:&Path,name:&str)->Result<Option<String>>{
    if let Ok(v)=env::var(name){if !v.is_empty(){return Ok(Some(v));}}
    // Compatibility with the existing Windows user-scoped configuration.
    // This helper only reads environment values; it cannot decide trust.
    if !cfg!(windows){return Ok(None);}
    let text=capture(Command::new("powershell.exe").current_dir(repo).args(["-NoProfile","-NonInteractive","-File"]).arg(repo.join("scripts/packaging-user-env.ps1")).arg(name))?;
    Ok((!text.is_empty()).then_some(text))
}
pub fn approval(o:&Options,repo:&Path)->Result<(PathBuf,String)>{
    if let (Some(p),Some(d))=(&o.approval,&o.digest){return Ok((p.clone(),d.clone()));}
    let p=env::var("BANDO_OCR_APPROVAL_MANIFEST").ok().filter(|s|!s.is_empty());
    let d=env::var("BANDO_OCR_APPROVAL_SHA256").ok().filter(|s|!s.is_empty());
    if p.is_some()||d.is_some(){
        return match (p,d){(Some(p),Some(d))=>Ok((p.into(),d)),_=>fail("Incomplete process OCR approval")};
    }
    match (env_value(repo,"BANDO_OCR_APPROVAL_MANIFEST")?,env_value(repo,"BANDO_OCR_APPROVAL_SHA256")?){
        (Some(p),Some(d))=>Ok((p.into(),d)),_=>fail("Independent OCR approval required")
    }
}
fn git(repo:&Path,args:&[&str])->Result<String>{capture(Command::new("git").current_dir(repo).args(args))}
pub fn same_checkout(repo:&Path,commit:&str)->Result<()>{
    if git(repo,&["rev-parse","HEAD"])?!=commit||!git(repo,&["status","--porcelain","--untracked-files=normal"])?.is_empty(){return fail("Release checkout changed or dirty");}Ok(())
}
pub fn source_ci(repo:&Path)->Result<String>{
    let commit=git(repo,&["rev-parse","HEAD"])?;
    if commit.len()!=40||!commit.bytes().all(|c|c.is_ascii_hexdigit()){return fail("Invalid Git commit");}
    same_checkout(repo,&commit)?;
    for lock in ["egui-app/Cargo.lock","crates/bando-data-access/Cargo.lock","security/auditor/win32-requirements.lock"]{git(repo,&["ls-files","--error-unmatch",lock])?;}
    let client=reqwest::blocking::Client::builder().timeout(Duration::from_secs(60)).user_agent("BANDO-HUB-packager").redirect(reqwest::redirect::Policy::none()).build()?;
    let api="https://api.github.com/repos/ThunderStrikerKR/TSBH";
    let get=|url:&str|->Result<Value>{Ok(client.get(url).header("Accept","application/vnd.github+json").send()?.error_for_status()?.json()?)};
    let runs=get(&format!("{api}/actions/runs?head_sha={commit}&per_page=100"))?;
    for (path,jobs) in [
        (".github/workflows/security-gitleaks.yml",&["history"][..]),
        (".github/workflows/security-dependency-audit.yml",&["rust (egui-app)","rust (crates/bando-data-access)","python","xlsx-resource"][..])
    ]{
        let run=select_run(&runs,&commit,path)?;
        let id=run["id"].as_u64().ok_or("Invalid CI run ID")?;
        let list=get(&format!("{api}/actions/runs/{id}/jobs?per_page=100"))?;
        verify_jobs(&list,&commit,run["run_attempt"].as_u64().ok_or("Missing run attempt")?,jobs)?;
        println!("[SECURITY] Verified source CI: {id}");
    }
    Ok(commit)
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
pub fn dependency_check(repo:&Path,scratch:&Path,source:&Path,baseline:bool,audit:bool)->Result<()>{
    // Keep the existing hash-pinned CPython bootstrap and Python dependency
    // validators until their independent replacement is proven.
    archive::directory(scratch)?;
    let mut cmd=Command::new("powershell.exe");
    cmd.current_dir(repo).args(["-NoProfile","-NonInteractive","-ExecutionPolicy","Bypass","-File"])
        .arg(repo.join("scripts/packaging-dependency-bridge.ps1")).arg("-WorkRoot").arg(scratch.join("tools")).arg("-Source").arg(source);
    if baseline{cmd.arg("-Baseline");}if audit{cmd.arg("-Audit");}
    run(&mut cmd)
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
    #[test]fn jobs_reject_wrong_attempt(){
        let j=json!({"total_count":1,"jobs":[{"name":"history","head_sha":"a","run_attempt":1,"status":"completed","conclusion":"success"}]});
        assert!(verify_jobs(&j,"a",1,&["history"]).is_ok());assert!(verify_jobs(&j,"a",2,&["history"]).is_err());
    }
}
