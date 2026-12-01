//! Paired benchmark injected into disposable baseline/candidate checkouts only.
use super::*;
use std::{hint::black_box, mem::size_of, time::Instant};
use windows_sys::Win32::{Foundation::{FILETIME,HANDLE},System::Threading::{GetCurrentProcess,GetProcessTimes}};
use sha2::{Digest,Sha256};

#[repr(C)]
struct ProcessMemory {
    cb:u32, page_fault_count:u32, peak_working_set:usize, working_set:usize,
    quota_peak_paged_pool:usize, quota_paged_pool:usize,
    quota_peak_nonpaged_pool:usize, quota_nonpaged_pool:usize,
    pagefile_usage:usize, peak_pagefile_usage:usize, private_usage:usize,
}
#[link(name="kernel32")]
extern "system" {
    fn K32GetProcessMemoryInfo(process:HANDLE,counters:*mut ProcessMemory,size:u32)->i32;
}
fn cpu_ticks()->(u64,u64){
    unsafe {
        let mut created:FILETIME=std::mem::zeroed();
        let mut exited:FILETIME=std::mem::zeroed();
        let mut kernel:FILETIME=std::mem::zeroed();
        let mut user:FILETIME=std::mem::zeroed();
        assert_ne!(GetProcessTimes(GetCurrentProcess(),&mut created,&mut exited,&mut kernel,&mut user),0);
        let ticks=|t:FILETIME|u64::from(t.dwHighDateTime)<<32|u64::from(t.dwLowDateTime);
        (ticks(user),ticks(kernel))
    }
}
fn memory()->ProcessMemory{
    unsafe{
        let mut m:ProcessMemory=std::mem::zeroed();
        m.cb=size_of::<ProcessMemory>() as u32;
        assert_ne!(K32GetProcessMemoryInfo(GetCurrentProcess(),&mut m,size_of::<ProcessMemory>() as u32),0);
        m
    }
}
struct Fixture(PathBuf);
impl Drop for Fixture {fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
#[test]
fn compare_native_boundaries(){
    assert_eq!(std::env::var("GITHUB_ACTIONS").as_deref(),Ok("true"),"CI-only synthetic benchmark");
    let parent=PathBuf::from(std::env::var_os("RUNNER_TEMP").expect("CI temp")).canonicalize().unwrap();
    let root=Fixture(parent.join(format!("bando-paired-{}",uuid::Uuid::new_v4())));
    std::fs::create_dir(&root.0).unwrap();
    let roaming=root.0.join("Roaming");
    let local=root.0.join("Local");
    std::fs::create_dir(&local).unwrap();
    for (name,_) in std::env::vars_os(){
        let k=name.to_string_lossy().to_ascii_uppercase();
        if k.starts_with("BANDO_EGUI_")||k.starts_with("BANDO_HUB_")||k.starts_with("BANDO_OCR_"){
            std::env::remove_var(name);
        }
    }
    std::env::set_var("APPDATA",&roaming);
    std::env::set_var("LOCALAPPDATA",&local);
    std::env::set_var("BANDO_HUB_GATEWAY","local");
    let db=tauri_database_path(&roaming).unwrap();
    std::fs::create_dir_all(db.parent().unwrap()).unwrap();
    test_workspace_init::initialize_new(&db).unwrap();
    let canonical=bind_existing_tauri_database().unwrap().unwrap();
    assert_eq!(canonical,db.canonicalize().unwrap());
    assert_eq!(authorized_business_write_path().unwrap(),canonical);
    let before=load().unwrap();
    let gateway=crate::gateway::from_environment().unwrap();
    let private=local.join("paired-private");
    let dir=crate::private_storage::private_directory(&private).unwrap();
    let file=dir.join("fixture.sqlite");
    std::fs::write(&file,b"synthetic").unwrap();
    crate::private_storage::protect_sqlite_files(&file).unwrap();
    let case=std::env::var("BANDO_PAIRED_CASE").unwrap();
    let (warm,iterations)=match case.as_str(){
        "P01_acl"=>(10,500),
        "P01_preview"=>(5,160),
        "P02_path"=>(10,1000),
        "P03_reply_open"=>(10,300),
        "P04_read"=>(10,300),
        "P04_shipping"=>(2,60),
        _=>panic!("unknown case"),
    };
    let mut last=String::new();
    let mut operation=|i:usize|{
        match case.as_str(){
            "P01_acl"=>{
                assert_eq!(crate::private_storage::private_directory(&private).unwrap(),dir);
                crate::private_storage::protect_sqlite_files(&file).unwrap();
                last="private-file-ok".into();
            },
            "P01_preview"=>{
                let source=gateway.load_working_source().unwrap();
                assert_eq!(source.revision,i as u64);
                let next=gateway.save_working_source(&source).unwrap();
                assert_eq!(next,(i+1) as u64);
                last=next.to_string();
            },
            "P02_path"=>{
                assert_eq!(authorized_business_write_path().unwrap(),canonical);
                last="canonical-standard-ok".into();
            },
            "P03_reply_open"=>{
                let (conn,base)=crate::factory_reply_inbox::open_db().unwrap();
                assert_eq!(base,canonical.parent().unwrap());
                black_box(&conn);
                last="reply-open-ok".into();
            },
            "P04_read"=>{
                let conn=open_read_projection().unwrap();
                conn.execute_batch("COMMIT").unwrap();
                last="read-snapshot-ok".into();
            },
            "P04_shipping"=>{
                let revision=load_settings_metadata().unwrap()["revision"].as_u64().unwrap();
                let name=format!("paired-perf-group-{i}");
                let result=gateway.mutate_shipping(revision,"create_group",serde_json::json!({"name":name})).unwrap();
                black_box(result);
                last=(i+1).to_string();
            },
            _=>unreachable!(),
        }
        black_box(&last);
    };
    for i in 0..warm{operation(i)}
    let start_mem=memory();
    let (u0,k0)=cpu_ticks();
    let started=Instant::now();
    for i in warm..warm+iterations{operation(i)}
    let elapsed=started.elapsed().as_nanos() as u64;
    let (u1,k1)=cpu_ticks();
    let end_mem=memory();
    drop(operation);
    // Verify returned/committed outcomes outside the measured segment.
    let after=load().unwrap();
    if case=="P04_shipping"{
        let groups=after["shipping"]["groups"].as_array().unwrap();
        for i in 0..warm+iterations{
            let name=format!("paired-perf-group-{i}");
            assert!(groups.iter().any(|g|g["name"].as_str()==Some(name.as_str())));
        }
        assert_eq!(after["revision"].as_u64().unwrap(),before["revision"].as_u64().unwrap()+(warm+iterations) as u64);
        last=format!("{}:{}",groups.len(),after["revision"]);
    }else{
        assert_eq!(before,after);
    }
    if case=="P01_preview"{
        let restored=gateway.load_working_source().unwrap();
        assert_eq!(restored.revision,(warm+iterations) as u64);
        assert!(restored.raw.is_empty()&&restored.drafts.is_empty());
        let mut stale=restored.clone();
        stale.revision-=1;
        assert!(gateway.save_working_source(&stale).is_err());
        assert_eq!(gateway.load_working_source().unwrap().revision,restored.revision);
    }
    assert_eq!(std::fs::read(&file).unwrap(),b"synthetic");
    let digest=format!("{:x}",Sha256::digest(last.as_bytes()));
    println!("PAIRED_PERF={}",serde_json::json!({
        "case":case,"iterations":iterations,"warmup":warm,
        "wall_ns":elapsed,"user_cpu_100ns":u1-u0,"kernel_cpu_100ns":k1-k0,
        "working_set_before_bytes":start_mem.working_set,
        "working_set_after_bytes":end_mem.working_set,
        "peak_working_set_before_bytes":start_mem.peak_working_set,
        "peak_working_set_bytes":end_mem.peak_working_set,
        "private_before_bytes":start_mem.private_usage,"private_after_bytes":end_mem.private_usage,
        "peak_commit_bytes":end_mem.peak_pagefile_usage,"outcome_digest":digest
    }));
}
