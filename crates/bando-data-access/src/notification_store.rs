//! Factory reply notification inbox and durable image archive journal.
//! Both use hub_notifications; read state is independent of business revisions.
use rusqlite::{params,Connection};
use serde_json::{json,Value};
fn err(e:impl std::fmt::Display)->String{e.to_string()}
fn text<'a>(v:&'a Value,k:&str)->&'a str{v[k].as_str().unwrap_or("")}
fn rows(v:&Value)->&[Value]{v.as_array().map(Vec::as_slice).unwrap_or(&[])}
fn initialize(conn:&Connection)->Result<(),String>{
    conn.execute_batch("CREATE TABLE IF NOT EXISTS hub_notifications(
        id TEXT PRIMARY KEY NOT NULL, at TEXT NOT NULL,
        read INTEGER NOT NULL DEFAULT 0 CHECK(read IN (0,1)), payload TEXT NOT NULL);").map_err(err)
}
fn insert(conn:&Connection,notice:&Value)->Result<(),String>{
    initialize(conn)?;
    conn.execute("INSERT OR IGNORE INTO hub_notifications(id,at,read,payload) VALUES (?1,?2,0,?3)",
        params![text(notice,"id"),text(notice,"at"),notice.to_string()]).map_err(err)?;
    Ok(())
}
pub(crate) fn record_factory_reply(conn:&Connection,state:&Value)->Result<(),String>{
    let Some(record)=rows(&state["factoryReplies"]).last() else{return Ok(())};
    for row in rows(&record["rows"]){
        let applied=row["applied"]==true;
        let changes=rows(&row["notificationChanges"]);
        if applied&&changes.is_empty(){continue;}
        let issue=crate::terminology::display_factory_issue(text(row,"issue"));
        let id=format!("{}:{}",text(record,"id"),row["row"]);
        let title=if applied{changes.iter().map(|c|crate::terminology::display_factory_field(text(c,"field"))).collect::<Vec<_>>().join(" / ")}
            else if issue.is_empty(){"공장 회신 반영 보류".into()}else{issue.clone()};
        let mut detail=vec![format!("수하인: {}",text(row,"name")),
            format!("{} / {}행",text(record,"filename"),row["row"]),
            format!("운송장번호: {}",text(row,"tracking")),
            if applied{"자동 반영 완료".into()}else{"반영 보류".into()}];
        for c in changes{detail.push(format!("{}: {} → {}",crate::terminology::display_factory_field(text(c,"field")),text(c,"before"),text(c,"after")));}
        if !issue.is_empty(){detail.push(issue);}
        insert(conn,&json!({"id":id,"at":record["at"],"source":"공장 회신",
            "tone":if applied{"info"}else{"error"},"title":title,"detail":detail.join("\n"),
            "filename":record["filename"],"orderId":row["orderId"],"shipmentId":row["shipmentId"],
            "replyId":record["id"],"row":row["row"],"changes":changes,"applied":applied,
            "issueCode":row["issueCode"]}))?;
    }
    Ok(())
}
pub fn record_file_error(conn:&Connection,id:&str,filename:&str,at:&str,detail:&str)->Result<(),String>{
    insert(conn,&json!({"id":format!("{id}:error"),"at":at,"source":"공장 회신",
        "tone":"error","title":"공장 회신 파일 처리 실패","detail":format!("{filename}\n{detail}"),"filename":filename}))
}
// A pending archive is a durable retry record, not a second order write.
// Keep its identity and original receipt information across restarts.
pub fn begin_image_archive(conn:&Connection,job:&Value)->Result<(),String>{
    if text(job,"source")!="발주 이미지"||text(job,"id").is_empty(){
        return Err("발주 이미지 보관 기록 형식 오류".into());
    }
    insert(conn,job)?;
    // INSERT OR IGNORE must not silently accept another notification's ID.
    let saved=find_image_archive_job(conn,text(job,"id"))?
        .ok_or("발주 이미지 보관 기록 ID가 다른 알림과 충돌합니다.")?;
    for field in ["orderId","imageKey","phase"]{
        if saved[field]!=job[field]{
            return Err("기존 발주 이미지 작업 식별자가 일치하지 않습니다.".into())
        }
    }
    Ok(())
}
pub fn find_image_archive_job(conn:&Connection,id:&str)->Result<Option<Value>,String>{
    use rusqlite::OptionalExtension;
    let exists:bool=conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='hub_notifications')",
        [],|row|row.get(0)).map_err(err)?;
    if !exists{return Ok(None)}
    let raw:Option<String>=conn.query_row("SELECT payload FROM hub_notifications WHERE id=?1
        AND json_extract(payload,'$.source')='발주 이미지'",[id],|r|r.get(0)).optional().map_err(err)?;
    raw.map(|value|serde_json::from_str(&value).map_err(err)).transpose()
}
// File movement is an external side effect, not an order revision.
// Carry current journal rows forward after the selected snapshot is copied.
pub(crate) fn preserve_image_archive_jobs(restored:&mut Connection,previous:&Connection)->Result<(),String>{
    let exists:bool=previous.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='hub_notifications')",
        [],|r|r.get(0)).map_err(err)?;
    if !exists{return Ok(())}
    let mut stmt=previous.prepare("SELECT id,at,read,payload FROM hub_notifications
        WHERE json_extract(payload,'$.source')='발주 이미지'").map_err(err)?;
    let mut rows=stmt.query_map([],|r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?,
        r.get::<_,i64>(2)?,r.get::<_,String>(3)?))).map_err(err)?;
    // No journal rows means no destination schema creation or transaction.
    let Some(first)=rows.next() else{return Ok(())};
    let first=first.map_err(err)?;
    let tx=restored.transaction().map_err(err)?;
    initialize(&tx)?;
    {
        // Compile once; stream the records without collecting the history.
        let mut upsert=tx.prepare("INSERT INTO hub_notifications(id,at,read,payload) VALUES(?1,?2,?3,?4)
            ON CONFLICT(id) DO UPDATE SET at=excluded.at,read=excluded.read,payload=excluded.payload
            WHERE json_extract(hub_notifications.payload,'$.source')='발주 이미지'").map_err(err)?;
        for row in std::iter::once(Ok(first)).chain(rows){
            let (id,at,read,payload)=row.map_err(err)?;
            let changed=upsert.execute(params![id,at,read,payload]).map_err(err)?;
            if changed!=1{return Err("복원 시 이미지 보관 기록 ID가 다른 알림과 충돌합니다.".into())}
        }
    }
    tx.commit().map_err(err)
}
pub fn unfinished_image_processing(conn:&Connection)->Result<Vec<Value>,String>{
    let exists:bool=conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='hub_notifications')",
        [],|row|row.get(0)).map_err(err)?;
    if !exists{return Ok(Vec::new())}
    let mut stmt=conn.prepare("SELECT p.payload FROM hub_notifications p
        WHERE json_extract(p.payload,'$.source')='발주 이미지'
          AND json_extract(p.payload,'$.phase')='processing'
          AND NOT EXISTS(SELECT 1 FROM hub_notifications x
            WHERE x.id IN ('image-return:'||json_extract(p.payload,'$.orderId'),
                           'image-archive:'||json_extract(p.payload,'$.orderId')))").map_err(err)?;
    let rows=stmt.query_map([],|r|r.get::<_,String>(0)).map_err(err)?;
    let mut jobs=Vec::new();
    for raw in rows{jobs.push(serde_json::from_str(&raw.map_err(err)?).map_err(err)?);}
    Ok(jobs)
}
pub fn image_archive_job(conn:&Connection,id:&str)->Result<Value,String>{
    find_image_archive_job(conn,id)?.ok_or("발주 이미지 보관 기록을 찾지 못했습니다.".into())
}
pub fn update_image_archive(conn:&Connection,job:&Value)->Result<(),String>{
    if text(job,"source")!="발주 이미지"||text(job,"id").is_empty(){
        return Err("발주 이미지 보관 기록 형식 오류".into())
    }
    let changed=conn.execute("UPDATE hub_notifications SET payload=?2,read=?3
        WHERE id=?1 AND json_extract(payload,'$.source')='발주 이미지'
        AND json_extract(payload,'$.orderId') IS json_extract(?2,'$.orderId')
        AND json_extract(payload,'$.imageKey') IS json_extract(?2,'$.imageKey')
        AND json_extract(payload,'$.phase') IS json_extract(?2,'$.phase')",
        params![text(job,"id"),job.to_string(),i64::from(job["dismissed"]==true)]).map_err(err)?;
    if changed!=1{return Err("발주 이미지 보관 기록을 찾지 못했습니다.".into())}
    Ok(())
}
pub fn load(conn:&Connection)->Result<Vec<Value>,String>{
    let exists:bool=conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='hub_notifications')",
        [],|row|row.get(0)).map_err(err)?;
    if !exists{return Ok(Vec::new());}
    let mut stmt=conn.prepare("SELECT payload,read FROM hub_notifications
        WHERE json_extract(payload,'$.source') IN ('공장 회신','발주 이미지')
        AND COALESCE(json_extract(payload,'$.dismissed'),0)=0 ORDER BY rowid DESC").map_err(err)?;
    let items=stmt.query_map([],|row|Ok((row.get::<_,String>(0)?,row.get::<_,i64>(1)?))).map_err(err)?;
    let mut result=Vec::new();
    for item in items{let (raw,read)=item.map_err(err)?;
        let mut v:Value=serde_json::from_str(&raw).map_err(err)?;
        v["read"]=json!(read!=0);result.push(v);}
    Ok(result)
}
pub fn mark_read(conn:&Connection,id:Option<&str>)->Result<(),String>{
    initialize(conn)?;
    conn.execute("UPDATE hub_notifications SET read=1 WHERE json_extract(payload,'$.source') IN ('공장 회신','발주 이미지')
        AND (?1 IS NULL OR id=?1)",params![id]).map_err(err)?;
    Ok(())
}
pub fn dismiss(conn:&Connection,id:Option<&str>)->Result<(),String>{
    initialize(conn)?;
    // Keep the identity to suppress repeated delivery of the same event.
    conn.execute("UPDATE hub_notifications SET read=1,payload=json_set(payload,'$.dismissed',1)
        WHERE (json_extract(payload,'$.source')='공장 회신' OR
            (json_extract(payload,'$.source')='발주 이미지' AND COALESCE(json_extract(payload,'$.archivePending'),0)=0))
        AND (?1 IS NULL OR id=?1)",params![id]).map_err(err)?;
    Ok(())
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn image_journal_persists_retries_and_preserves_factory_notifications(){
        let conn=Connection::open_in_memory().unwrap();
        record_file_error(&conn,"sample","reply.xlsx","2026-11-28","합성 오류").unwrap();
        let factory=load(&conn).unwrap();
        let mut job=json!({"id":"image-processing:one","at":"2026-11-30","source":"발주 이미지",
            "orderId":"one","imageKey":"synthetic-key","phase":"processing",
            "archivePending":false,"dismissed":true,"awaitingReceipt":true});
        begin_image_archive(&conn,&job).unwrap();
        begin_image_archive(&conn,&job).unwrap();
        assert_eq!(unfinished_image_processing(&conn).unwrap(),vec![job.clone()]);
        let mut bad=job.clone();bad["imageKey"]=json!("other");
        assert!(begin_image_archive(&conn,&bad).is_err());
        assert!(update_image_archive(&conn,&bad).is_err());
        assert_eq!(image_archive_job(&conn,"image-processing:one").unwrap(),job);
        let mut collision=job.clone();collision["id"]=json!("sample:error");
        assert!(begin_image_archive(&conn,&collision).is_err());
        assert!(update_image_archive(&conn,&collision).is_err());
        job["awaitingReceipt"]=json!(false);
        job["archivePending"]=json!(true);
        job["dismissed"]=json!(false);
        update_image_archive(&conn,&job).unwrap();
        let visible=load(&conn).unwrap();
        assert_eq!(visible.len(),2);
        assert!(visible.contains(&factory[0]));
        mark_read(&conn,Some("image-processing:one")).unwrap();
        dismiss(&conn,None).unwrap();
        let visible=load(&conn).unwrap();
        assert_eq!(visible.len(),1);
        assert_eq!(visible[0]["id"],"image-processing:one");
        assert_eq!(visible[0]["read"],true);
        assert_eq!(image_archive_job(&conn,"image-processing:one").unwrap(),job);
        let return_job=json!({"id":"image-return:one","at":"2026-11-30","source":"발주 이미지",
            "orderId":"one","imageKey":"synthetic-key","phase":"return","archivePending":true});
        begin_image_archive(&conn,&return_job).unwrap();
        assert!(unfinished_image_processing(&conn).unwrap().is_empty());
        // Reuse the existing restore merge, never roll back current image side effects.
        let mut restored=Connection::open_in_memory().unwrap();
        preserve_image_archive_jobs(&mut restored,&conn).unwrap();
        assert_eq!(image_archive_job(&restored,"image-processing:one").unwrap(),job);
        assert_eq!(image_archive_job(&restored,"image-return:one").unwrap(),return_job);
        assert_eq!(load(&restored).unwrap().len(),2);
    }

    #[test]
    fn image_journal_reads_do_not_initialize_storage(){
        let conn=Connection::open_in_memory().unwrap();
        conn.execute_batch("PRAGMA query_only=ON;").unwrap();
        assert!(find_image_archive_job(&conn,"missing").unwrap().is_none());
        assert!(unfinished_image_processing(&conn).unwrap().is_empty());
        assert_eq!(conn.query_row("SELECT count(*) FROM sqlite_master WHERE name='hub_notifications'",[],|r|r.get::<_,i64>(0)).unwrap(),0);
    }

    // Frozen ac0795a implementation, only compiled in the test binary.
    fn merge_before(restored:&mut Connection,previous:&Connection)->Result<(),String>{
        let exists:bool=previous.query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='hub_notifications')",
            [],|r|r.get(0)).map_err(err)?;
        if !exists{return Ok(())}
        let mut stmt=previous.prepare("SELECT id,at,read,payload FROM hub_notifications
            WHERE json_extract(payload,'$.source')='발주 이미지'").map_err(err)?;
        let rows=stmt.query_map([],|r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?,
            r.get::<_,i64>(2)?,r.get::<_,String>(3)?))).map_err(err)?;
        let tx=restored.transaction().map_err(err)?;
        initialize(&tx)?;
        for row in rows{
            let (id,at,read,payload)=row.map_err(err)?;
            let changed=tx.execute("INSERT INTO hub_notifications(id,at,read,payload) VALUES(?1,?2,?3,?4)
                ON CONFLICT(id) DO UPDATE SET at=excluded.at,read=excluded.read,payload=excluded.payload
                WHERE json_extract(hub_notifications.payload,'$.source')='발주 이미지'",
                params![id,at,read,payload]).map_err(err)?;
            if changed!=1{return Err("복원 시 이미지 보관 기록 ID가 다른 알림과 충돌합니다.".into())}
        }
        tx.commit().map_err(err)
    }
    
    #[cfg(windows)]
    fn working_set()->(usize,usize){
        #[repr(C)]
        struct Counters{
            cb:u32,faults:u32,peak_working:usize,working:usize,
            peak_paged:usize,paged:usize,peak_nonpaged:usize,nonpaged:usize,
            pagefile:usize,peak_pagefile:usize,
        }
        #[link(name="kernel32")]
        extern "system"{
            fn GetCurrentProcess()->*mut std::ffi::c_void;
            fn K32GetProcessMemoryInfo(process:*mut std::ffi::c_void,counters:*mut Counters,size:u32)->i32;
        }
        let mut c:Counters=unsafe{std::mem::zeroed()};
        c.cb=std::mem::size_of::<Counters>() as u32;
        assert_ne!(unsafe{K32GetProcessMemoryInfo(GetCurrentProcess(),&mut c,c.cb)},0);
        (c.working,c.peak_working)
    }

    // Explicit, one-process-per-sample release benchmark; never normal CI.
    #[cfg(windows)]
    #[test]
    #[ignore = "opt-in isolated image journal benchmark"]
    fn benchmark_image_journal_merge(){
        use sha2::{Digest,Sha256};
        use std::{fs,time::Instant};
        struct Temp(std::path::PathBuf);
        impl Drop for Temp{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
        fn sqlite_memory(reset:bool)->(i64,i64){
            let (mut current,mut peak)=(0i64,0i64);
            let rc=unsafe{rusqlite::ffi::sqlite3_status64(rusqlite::ffi::SQLITE_STATUS_MEMORY_USED,
                &mut current,&mut peak,i32::from(reset))};
            assert_eq!(rc,0);
            (current,peak)
        }
        let mode=std::env::var("BANDO_JOURNAL_BENCH_MODE").unwrap();
        let count:usize=std::env::var("BANDO_JOURNAL_BENCH_COUNT").unwrap().parse().unwrap();
        assert!(matches!(mode.as_str(),"before"|"after"));
        assert!(matches!(count,10_000|100_000));
        let root=Temp(std::env::temp_dir().join(format!("bando-journal-bench-{}",std::process::id())));
        fs::create_dir(&root.0).unwrap();
        let src=root.0.join("previous.sqlite");
        let dst=root.0.join("restored.sqlite");
        for (path,is_previous) in [(&src,true),(&dst,false)]{
            let mut conn=Connection::open(path).unwrap();
            initialize(&conn).unwrap();
            let tx=conn.transaction().unwrap();
            {
                let mut insert=tx.prepare("INSERT INTO hub_notifications(id,at,read,payload) VALUES(?1,?2,?3,?4)").unwrap();
                // Count is the number of image rows in the safety snapshot.
                // Half already exist in the restored DB with older data.
                let end=if is_previous{count}else{count/2};
                let at=if is_previous{"new"}else{"old"};
                for i in 0..end{
                    let id=format!("image-archive:{i:08}");
                    let payload=json!({"id":id,"at":at,"source":"발주 이미지",
                        "phase":"library","orderId":format!("order-{i}"),"imageKey":format!("key-{i}"),
                        "destination":format!("{at}/2026/12/합성거래처/{i:08}.png"),
                        "archivePending":!is_previous,"dismissed":is_previous});
                    insert.execute(params![id,at,i64::from(is_previous),payload.to_string()]).unwrap();
                }
                for i in 0..count/4{
                    let id=format!("factory-{i:08}");
                    let payload=json!({"id":id,"source":"공장 회신","detail":at});
                    insert.execute(params![id,at,0,payload.to_string()]).unwrap();
                }
            }
            tx.commit().unwrap();
        }
        // Reopen files so the measured operation does not reuse setup handles.
        let previous=Connection::open_with_flags(&src,rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
        let mut restored=Connection::open(&dst).unwrap();
        let (ws_before,ws_peak_before)=working_set();
        let (sqlite_before,_)=sqlite_memory(true);
        let start=Instant::now();
        if mode=="before"{merge_before(&mut restored,&previous).unwrap();}
        else{preserve_image_archive_jobs(&mut restored,&previous).unwrap();}
        let elapsed=start.elapsed().as_nanos();
        let (sqlite_after,sqlite_peak)=sqlite_memory(false);
        let (ws_after,ws_peak)=working_set();
        // Verify all expected rows, not just counts; digest full ordered SQL
        // result so the CI compares both implementations byte-for-byte.
        let mut stmt=restored.prepare("SELECT id,at,read,payload FROM hub_notifications ORDER BY id").unwrap();
        let rows=stmt.query_map([],|r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?,
            r.get::<_,i64>(2)?,r.get::<_,String>(3)?))).unwrap();
        let mut digest=Sha256::new();
        let mut images=0;
        let mut factories=0;
        for row in rows{
            let (id,at,read,payload)=row.unwrap();
            let value:Value=serde_json::from_str(&payload).unwrap();
            assert_eq!(value["id"],id);
            if let Some(index)=id.strip_prefix("image-archive:"){
                let i:usize=index.parse().unwrap();
                assert!(i<count);
                assert_eq!(at,"new");assert_eq!(read,1);
                assert_eq!(value["source"],"발주 이미지");
                assert_eq!(value["imageKey"],format!("key-{i}"));
                assert_eq!(value["destination"],format!("new/2026/12/합성거래처/{i:08}.png"));
                assert_eq!(value["archivePending"],false);assert_eq!(value["dismissed"],true);
                images+=1;
            }else{
                assert!(id.starts_with("factory-"));assert_eq!(at,"old");assert_eq!(read,0);
                assert_eq!(value["source"],"공장 회신");assert_eq!(value["detail"],"old");
                factories+=1;
            }
            digest.update(serde_json::to_vec(&(id,at,read,payload)).unwrap());
            digest.update(b"\n");
        }
        assert_eq!(images,count);assert_eq!(factories,count/4);
        println!("JOURNAL_BENCH {}",json!({"mode":mode,"rows":count,"elapsed_ns":elapsed as u64,
            "sqlite_before_bytes":sqlite_before,"sqlite_after_bytes":sqlite_after,"sqlite_peak_bytes":sqlite_peak,
            "working_before_bytes":ws_before,"working_after_bytes":ws_after,
            "process_peak_before_bytes":ws_peak_before,"process_peak_bytes":ws_peak,
            "digest":format!("{:x}",digest.finalize())}));
    }

    #[test]
    fn load_does_not_create_or_modify_notification_storage(){
        let conn=Connection::open_in_memory().unwrap();
        conn.execute_batch("PRAGMA query_only=ON;").unwrap();
        assert!(load(&conn).unwrap().is_empty());
        let count:i64=conn.query_row("SELECT count(*) FROM sqlite_master WHERE name='hub_notifications'",[],|r|r.get(0)).unwrap();
        assert_eq!(count,0);
        conn.execute_batch("PRAGMA query_only=OFF;").unwrap();
        record_file_error(&conn,"sample","reply.xlsx","2026-11-28","합성 오류").unwrap();
        conn.execute_batch("PRAGMA query_only=ON;").unwrap();
        assert_eq!(load(&conn).unwrap().len(),1);
    }
    #[test]
    fn every_business_hold_is_visible_unread_and_deduplicated(){
        let conn=Connection::open_in_memory().unwrap();
        let cases=[
            ("NO_MATCH","일치하는 공장 발송 배송 건이 없습니다."),
            ("AMBIGUOUS_TARGET","배송 건이 여러 개입니다. 연결 대상 확인 필요"),
            ("INVALID_TRACKING","Q열 운송장번호가 없거나 올바르지 않습니다."),
            ("INVALID_FREIGHT","G열 출고 운임은 0 이상의 정수로 입력하세요."),
            ("DUPLICATE_TRACKING","운송장번호가 다른 배송 건에 이미 연결되어 있습니다."),
        ];
        let mut entries=vec![json!({"row":2,"applied":true})];
        for (i,(code,issue)) in cases.iter().enumerate(){
            entries.push(json!({"row":i+3,"name":"합성 수하인","applied":false,
                "issueCode":code,"issue":issue}));
        }
        let state=json!({"factoryReplies":[{"id":"five-holds","at":"2026-11-27",
            "filename":"reply.xlsx","rows":entries}]});
        record_factory_reply(&conn,&state).unwrap();
        record_factory_reply(&conn,&state).unwrap();
        let notices=load(&conn).unwrap();
        assert_eq!(notices.len(),cases.len());
        for (i,(code,issue)) in cases.iter().enumerate(){
            let id=format!("five-holds:{}",i+3);
            let notice=notices.iter().find(|n|n["id"].as_str()==Some(id.as_str())).unwrap();
            assert_eq!(notice["issueCode"].as_str(),Some(*code));
            assert_eq!(notice["read"],false);
            assert_eq!(notice["applied"],false);
            assert_eq!(notice["tone"],"error");
            assert_eq!(notice["title"],crate::terminology::display_factory_issue(issue));
            assert_eq!(notice["filename"],"reply.xlsx");
            assert_eq!(notice["row"],json!(i+3));
        }
        mark_read(&conn,Some("five-holds:3")).unwrap();
        dismiss(&conn,Some("five-holds:4")).unwrap();
        record_factory_reply(&conn,&state).unwrap();
        let notices=load(&conn).unwrap();
        assert_eq!(notices.len(),4);
        assert!(notices.iter().any(|n|n["id"]=="five-holds:3"&&n["read"]==true));
        assert!(!notices.iter().any(|n|n["id"]=="five-holds:4"));
    }
    #[test]
    fn normal_replies_are_silent_and_changes_and_holds_are_persistent_and_deduplicated(){
        let conn=Connection::open_in_memory().unwrap();
        let state=json!({"factoryReplies":[{"id":"reply","at":"2026-11-27","filename":"reply.xlsx","rows":[
            {"row":2,"applied":true},{"row":3,"applied":true,"notificationChanges":[{"field":"실제 운임 변경","before":"3000원","after":"4000원"}]},
            {"row":4,"issue":"일치하는 공장 발송 배송 건이 없습니다."},{"row":5,"issue":"운송장번호가 다른 배송 건에 이미 연결되어 있습니다."}]}]});
        record_factory_reply(&conn,&state).unwrap();record_factory_reply(&conn,&state).unwrap();
        assert_eq!(load(&conn).unwrap().len(),3);
        assert!(load(&conn).unwrap().iter().any(|n|n["id"]=="reply:3"&&n["title"]=="출고 운임 변경"));
        mark_read(&conn,Some("reply:3")).unwrap();
        assert!(load(&conn).unwrap().iter().any(|n|n["id"]=="reply:3"&&n["read"]==true));
        dismiss(&conn,Some("reply:3")).unwrap();
        record_factory_reply(&conn,&state).unwrap();
        assert_eq!(load(&conn).unwrap().len(),2);
    }
}
