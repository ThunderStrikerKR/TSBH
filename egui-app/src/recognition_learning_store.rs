//! Versioned derived recognition counts. No source document or recipient
//! values are copied into this store. Never use this diagnostic cache to
//! change a recognition decision until lifecycle reconciliation is wired.
use rusqlite::{params,Connection,OptionalExtension,Transaction};
use sha2::{Digest,Sha256};
use serde_json::{json,Value};
use std::collections::{BTreeMap,BTreeSet};


const FEATURE_VERSION:i64=2;
// Bump whenever the meaning of a contribution or its input changes,
// even if the public context feature keys stay the same.
const CONTRIBUTION_VERSION:i64=19;
pub(super) fn contribution_version()->i64{CONTRIBUTION_VERSION}
const SCALARS:[&str;7]=["observationCount","independentOrders","weakIndependentOrders",
    "weakUnchangedCount","explicitCorrectionCount","explicitCorrectionOrders","pendingCorrectionCount"];
const MAPS:[&str;6]=["weakCandidates","explicitPositiveCandidates","explicitNegativeCandidates",
    "weakCandidateOrders","explicitPositiveCandidateOrders","explicitNegativeCandidateOrders"];
pub(super) type Fact=(String,String,String,String,i64);

// Keep storage failures distinct from an invalid order's evidence until
// recovery decides whether independent orders may safely continue.
#[derive(Debug)]
pub(super) enum LearningError{
    Database(rusqlite::Error),
    Evidence(String),
}
impl LearningError{
    // Use only at a read of stored values belonging to one order.
    // Statement/schema/connection failures and shared aggregates keep
    // the ordinary Database conversion.
    pub(super) fn order_row(error:rusqlite::Error)->Self{
        match error{
            e @ (rusqlite::Error::InvalidColumnType(..) |
                rusqlite::Error::FromSqlConversionFailure(..) |
                rusqlite::Error::IntegralValueOutOfRange(..))=>Self::Evidence(e.to_string()),
            e=>Self::Database(e),
        }
    }
    pub(super) fn storage_failure(&self)->bool{
        match self{
            Self::Database(rusqlite::Error::SqliteFailure(code,_))=>
                code.code!=rusqlite::ErrorCode::ConstraintViolation,
            Self::Database(_)=>true,
            Self::Evidence(_)=>false,
        }
    }
}
impl From<rusqlite::Error> for LearningError{
    fn from(value:rusqlite::Error)->Self{Self::Database(value)}
}
impl From<String> for LearningError{
    fn from(value:String)->Self{Self::Evidence(value)}
}
impl From<&str> for LearningError{
    fn from(value:&str)->Self{Self::Evidence(value.to_owned())}
}
impl From<LearningError> for String{
    fn from(value:LearningError)->Self{
        match value{LearningError::Database(e)=>e.to_string(),LearningError::Evidence(e)=>e}
    }
}

// Only constructed by verification of the source fingerprint and fact proof.
// The foreground caller retains it for a single audit read transaction.
#[derive(PartialEq,Eq)]
pub(super) struct VerifiedFacts(Vec<Fact>);
impl VerifiedFacts{
    pub(super) fn len(&self)->usize{self.0.len()}
    pub(super) fn memory_bytes(&self)->usize{
        self.0.iter().fold(self.0.capacity().saturating_mul(std::mem::size_of::<Fact>()),|n,(f,k,m,c,_)|
            n.saturating_add(f.capacity()).saturating_add(k.capacity()).saturating_add(m.capacity()).saturating_add(c.capacity()))
    }
    fn as_slice(&self)->&[Fact]{&self.0}
    pub(super) fn proof(&self)->Result<String,String>{fact_proof(&self.0)}
    pub(super) fn candidate_orders(&self,key:&Value)->Result<Option<Value>,String>{
        let mut counts=json!({"weakCandidateOrders":{},"explicitPositiveCandidateOrders":{},
            "explicitNegativeCandidateOrders":{}});
        let mut present=false;
        for (family,context,metric,candidate,amount) in &self.0{
            if family!="fieldContextStatistics"||!matches!(metric.as_str(),
                "weakCandidateOrders"|"explicitPositiveCandidateOrders"|"explicitNegativeCandidateOrders"){
                continue;
            }
            let stored:Value=serde_json::from_str(context).map_err(|_|"학습 문맥 키 오류")?;
            if stored!=*key{continue;}
            if *amount!=1||candidate.is_empty(){return Err("독립 주문 기여량 규격 오류".into());}
            counts[metric.as_str()][candidate.as_str()]=json!(amount);
            present=true;
        }
        Ok(present.then_some(counts))
    }
}

pub(super) fn prepare(conn:&Connection)->Result<(),String>{
    conn.execute_batch("CREATE TABLE IF NOT EXISTS recognition_learning_meta(
        key TEXT PRIMARY KEY,value INTEGER NOT NULL);
        INSERT OR IGNORE INTO recognition_learning_meta VALUES('schema',1);
        CREATE TABLE IF NOT EXISTS recognition_learning_orders(
        scope TEXT NOT NULL,feature_version INTEGER NOT NULL,order_id TEXT NOT NULL,
        PRIMARY KEY(scope,feature_version,order_id));
        CREATE TABLE IF NOT EXISTS recognition_learning_facts(
        scope TEXT NOT NULL,feature_version INTEGER NOT NULL,order_id TEXT NOT NULL,
        family TEXT NOT NULL,context_key TEXT NOT NULL,metric TEXT NOT NULL,candidate TEXT NOT NULL,
        amount INTEGER NOT NULL CHECK(typeof(amount)='integer' AND amount>0),
        PRIMARY KEY(scope,feature_version,order_id,family,context_key,metric,candidate),
        FOREIGN KEY(scope,feature_version,order_id) REFERENCES recognition_learning_orders
          (scope,feature_version,order_id) ON DELETE CASCADE);
        CREATE TABLE IF NOT EXISTS recognition_learning_totals(
        scope TEXT NOT NULL,feature_version INTEGER NOT NULL,family TEXT NOT NULL,
        context_key TEXT NOT NULL,metric TEXT NOT NULL,candidate TEXT NOT NULL,
        amount INTEGER NOT NULL CHECK(typeof(amount)='integer' AND amount>=0),
        PRIMARY KEY(scope,feature_version,family,context_key,metric,candidate));
        CREATE TABLE IF NOT EXISTS recognition_learning_fingerprints(
        scope TEXT NOT NULL,feature_version INTEGER NOT NULL,order_id TEXT NOT NULL,
        contribution_version INTEGER NOT NULL,
        fingerprint TEXT NOT NULL CHECK(length(fingerprint)=64),
        fact_count INTEGER NOT NULL CHECK(typeof(fact_count)='integer' AND fact_count>=0),
        PRIMARY KEY(scope,feature_version,order_id));
        CREATE TABLE IF NOT EXISTS recognition_learning_fact_proofs(
        scope TEXT NOT NULL,feature_version INTEGER NOT NULL,order_id TEXT NOT NULL,
        digest TEXT NOT NULL CHECK(length(digest)=64),
        PRIMARY KEY(scope,feature_version,order_id),
        FOREIGN KEY(scope,feature_version,order_id) REFERENCES recognition_learning_fingerprints
          (scope,feature_version,order_id) ON DELETE CASCADE);
        CREATE TABLE IF NOT EXISTS recognition_learning_pending(
        scope TEXT NOT NULL,feature_version INTEGER NOT NULL,order_id TEXT NOT NULL,
        PRIMARY KEY(scope,feature_version,order_id));
        CREATE INDEX IF NOT EXISTS recognition_learning_facts_context
        ON recognition_learning_facts(scope,feature_version,family,context_key,order_id);
        CREATE TABLE IF NOT EXISTS recognition_learning_fit_review(
        scope TEXT NOT NULL,feature_version INTEGER NOT NULL,context_key TEXT NOT NULL,
        generation INTEGER NOT NULL,completed INTEGER NOT NULL DEFAULT 0,
        last_input TEXT,reserved_input TEXT,used_holdout TEXT NOT NULL DEFAULT '[]',
        diagnostic TEXT,reserved_holdout_digest TEXT,
        PRIMARY KEY(scope,feature_version,context_key));")
        .map_err(|e|e.to_string())?;
    let version:i64=conn.query_row("SELECT value FROM recognition_learning_meta WHERE key='schema'",[],|r|r.get(0)).map_err(|e|e.to_string())?;
    if version!=1{return Err("지원하지 않는 학습 저장소 스키마입니다.".into());}
    // Existing cumulative consumption is not a proof of the last reservation.
    // Old rows retain NULL and cannot retry that reservation as identical.
    let has_digest=||conn.query_row("SELECT EXISTS(SELECT 1 FROM pragma_table_info('recognition_learning_fit_review')
        WHERE name='reserved_holdout_digest')",[],|r|r.get::<_,bool>(0)).map_err(|e|e.to_string());
    if !has_digest()?{
        if let Err(error)=conn.execute_batch("ALTER TABLE recognition_learning_fit_review ADD COLUMN reserved_holdout_digest TEXT;"){
            if !has_digest()?{return Err(error.to_string());}
        }
    }
    Ok(())
}

// Approval storage is created only in the real authorized write branch.
fn prepare_approval(tx:&Transaction<'_>)->Result<(),String>{
    tx.execute_batch("CREATE TABLE IF NOT EXISTS recognition_learning_approval(
        scope TEXT NOT NULL,feature_version INTEGER NOT NULL,context_key TEXT NOT NULL,
        current TEXT,previous TEXT,
        PRIMARY KEY(scope,feature_version,context_key));").map_err(|e|e.to_string())
}
pub(super) fn approval_storage_exists(tx:&Transaction<'_>)->Result<bool,String>{
    tx.query_row("SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table'
        AND name='recognition_learning_approval')",[],|r|r.get(0)).map_err(|e|e.to_string())
}
// Query only orders actually referenced by either existing approval slot.
// An operation-local read result, not a new index or durable cache.
pub(super) struct ApprovalReferences{
    rows:Vec<(String,[Option<(String,Value)>;2])>,
    pub(super) orders:BTreeSet<String>,
    pub(super) held:usize,
}
pub(super) fn approval_references(tx:&Transaction<'_>,scope:&str,ids:Option<&[String]>)->Result<ApprovalReferences,String>{
    let mut result=ApprovalReferences{rows:Vec::new(),orders:BTreeSet::new(),held:0};
    if ids.is_some_and(<[String]>::is_empty)||!approval_storage_exists(tx)?{return Ok(result);}
    let encoded=ids.map(serde_json::to_string).transpose().map_err(|e|e.to_string())?;
    let mut stmt=tx.prepare("SELECT context_key,current,previous FROM recognition_learning_approval a
        WHERE scope=?1 AND feature_version=?2 AND
        (?3 IS NULL
         OR (a.current IS NOT NULL AND CASE WHEN json_valid(a.current) THEN
             COALESCE(json_type(a.current,'$.evidence'),'missing')<>'object'
             OR NOT EXISTS(SELECT 1 FROM json_each(a.current,'$.evidence')) ELSE 1 END)
         OR (a.previous IS NOT NULL AND CASE WHEN json_valid(a.previous) THEN
             COALESCE(json_type(a.previous,'$.evidence'),'missing')<>'object'
             OR NOT EXISTS(SELECT 1 FROM json_each(a.previous,'$.evidence')) ELSE 1 END)
         OR EXISTS(SELECT 1 FROM json_each(CASE WHEN json_valid(a.current) THEN a.current ELSE NULL END,'$.evidence')
            WHERE key IN (SELECT value FROM json_each(?3))) OR
         EXISTS(SELECT 1 FROM json_each(CASE WHEN json_valid(a.previous) THEN a.previous ELSE NULL END,'$.evidence')
            WHERE key IN (SELECT value FROM json_each(?3))))").map_err(|e|e.to_string())?;
    let selected=ids.map(|ids|ids.iter().map(String::as_str).collect::<BTreeSet<_>>());
    let rows=stmt.query_map(params![scope,FEATURE_VERSION,encoded],|r|
        Ok((r.get::<_,String>(0)?,r.get::<_,rusqlite::types::Value>(1)?,r.get::<_,rusqlite::types::Value>(2)?)))
        .map_err(|e|e.to_string())?;
    for row in rows{
        let (key,current,previous)=match row{
            Ok(row)=>row,
            Err(error)=>{
                let error=LearningError::order_row(error);
                if error.storage_failure(){return Err(error.into());}
                result.held+=1;
                continue;
            }
        };
        let mut slots:[Option<(String,Value)>;2]=Default::default();
        for (i,encoded) in [current,previous].into_iter().enumerate(){
            let encoded=match encoded{
                rusqlite::types::Value::Null=>continue,
                rusqlite::types::Value::Text(s)=>s,
                _=>{result.held+=1;continue;}
            };
            let record:Value=match serde_json::from_str(&encoded){
                Ok(record)=>record,
                Err(_)=>{result.held+=1;continue;}
            };
            let Some(evidence)=record["evidence"].as_object().filter(|e|!e.is_empty())else{
                result.held+=1;continue;
            };
            let mut relevant=false;
            for id in evidence.keys().filter(|id|selected.as_ref().is_none_or(|ids|ids.contains(id.as_str()))){
                result.orders.insert(id.clone());
                relevant=true;
            }
            if relevant{slots[i]=Some((encoded,record));}
        }
        if slots.iter().any(Option::is_some){result.rows.push((key,slots));}
    }
    Ok(result)
}
fn facts(report:&Value)->Result<Vec<Fact>,String>{
    if report["featureVersion"]!=FEATURE_VERSION || report["uniqueOrders"]!=1 ||
        report["status"]!="diagnostic_only" || report["eligibleForDurableLearning"]!=false{
        return Err("학습 기여량 규격이 다릅니다.".into());
    }
    if report["auditCoverage"]["verifiedManifestOrders"]!=1{return Ok(Vec::new());}
    let mut out=BTreeMap::new();
    for (family,key_field) in [("statistics","key"),("fieldStatistics","task"),("fieldContextStatistics","key")]{
        for row in report[family].as_array().ok_or("학습 통계 목록 오류")?{
            let key=row[key_field].as_str().filter(|v|!v.is_empty()&&v.len()<=8192).ok_or("학습 문맥 키 오류")?;
            let counts=row["counts"].as_object().ok_or("학습 카운터 오류")?;
            if counts.get("independentOrders").and_then(Value::as_u64)!=Some(1) ||
                counts.get("eligibleForAutomaticDecision")!=Some(&Value::Bool(false)){
                return Err("주문별 독립 표본 규격 오류".into());
            }
            let mut insert=|metric:&str,candidate:&str,value:&Value|->Result<(),String>{
                let n=value.as_u64().and_then(|v|i64::try_from(v).ok()).ok_or("학습 카운터 범위 오류")?;
                if candidate.len()>1024{return Err("학습 후보 키 한도 초과".into());}
                if n>0 && out.insert((family.to_owned(),key.to_owned(),metric.to_owned(),candidate.to_owned()),n).is_some(){
                    return Err("중복 학습 기여량".into());
                }
                if out.len()>100_000{return Err("주문별 학습 기여량 한도 초과".into());}
                Ok(())
            };
            for metric in SCALARS.into_iter().chain(["unresolvedCount"]){
                insert(metric,"",counts.get(metric).ok_or("학습 카운터 누락")?)?;
            }
            for metric in MAPS{
                for (candidate,value) in counts.get(metric).and_then(Value::as_object).ok_or("학습 후보 카운터 누락")?{
                    if candidate.is_empty(){return Err("학습 후보 키 누락".into());}
                    insert(metric,candidate,value)?;
                }
            }
        }
    }
    Ok(out.into_iter().map(|((family,key,metric,candidate),n)|(family,key,metric,candidate,n)).collect())
}

fn existing(tx:&Transaction<'_>,scope:&str,id:&str)->Result<Vec<Fact>,LearningError>{
    let mut stmt=tx.prepare("SELECT family,context_key,metric,candidate,amount FROM recognition_learning_facts
        WHERE scope=?1 AND feature_version=?2 AND order_id=?3 ORDER BY family,context_key,metric,candidate")
        ?;
    let rows=stmt.query_map(params![scope,FEATURE_VERSION,id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?)))
        ?;
    Ok(rows.collect::<Result<Vec<_>,_>>().map_err(LearningError::order_row)?)
}

// Validate the affected aggregate keys against the authoritative facts
// in the same transaction as the delta. This is a read-only check of
// touched keys, not a rebuild or a second contribution calculation.
fn verify_affected_totals(tx:&Transaction<'_>,scope:&str,old:&[Fact],new:&[Fact])->Result<(),LearningError>{
    let keys=old.iter().chain(new).map(|f|(&f.0,&f.1,&f.2,&f.3)).collect::<BTreeSet<_>>();
    let mut stmt=tx.prepare_cached("SELECT
        (SELECT SUM(amount) FROM recognition_learning_facts
         WHERE scope=?1 AND feature_version=?2 AND family=?3 AND context_key=?4 AND metric=?5 AND candidate=?6),
        (SELECT amount FROM recognition_learning_totals
         WHERE scope=?1 AND feature_version=?2 AND family=?3 AND context_key=?4 AND metric=?5 AND candidate=?6)")
        ?;
    for (family,key,metric,candidate) in keys{
        let (expected,stored):(Option<i64>,Option<i64>)=stmt.query_row(
            params![scope,FEATURE_VERSION,family,key,metric,candidate],|r|Ok((r.get(0)?,r.get(1)?)))
            ?;
        if expected!=stored{return Err("기존 학습 합계 불일치: 갱신을 중단했습니다.".into());}
    }
    Ok(())
}
fn replace(tx:&Transaction<'_>,scope:&str,id:&str,new:&[Fact],source_changed:bool)->Result<bool,LearningError>{
    let old=existing(tx,scope,id)?;
    // A previously sealed contribution must be verified even on a source
    // cache miss or inactive order. Never subtract corrupted derived facts.
    let proof:Option<String>=tx.query_row("SELECT digest FROM recognition_learning_fact_proofs
        WHERE scope=?1 AND feature_version=?2 AND order_id=?3",
        params![scope,FEATURE_VERSION,id],|r|r.get(0)).optional().map_err(LearningError::order_row)?;
    if let Some(proof)=proof{
        if fact_proof(&old)?!=proof{return Err("기존 학습 기여 내용 손상".into());}
    }
    verify_affected_totals(tx,scope,&old,new)?;
    if source_changed||old!=new{
        // Only contexts with actual candidate-order contributions can
        // enter the native initial type review. Include removed keys and
        // same-fact source changes: labels and frozen inputs can change.
        let mut affected=BTreeSet::new();
        for (family,key,metric,_,_) in old.iter().chain(new){
            if family!="fieldContextStatistics"||!matches!(metric.as_str(),
                "weakCandidateOrders"|"explicitPositiveCandidateOrders"|"explicitNegativeCandidateOrders"){continue;}
            let context:Value=serde_json::from_str(key).map_err(|_|"학습 문맥 키 오류")?;
            if context["task"]=="type"&&context["feature"].is_null(){affected.insert(key);}
        }
        for key in affected{
            tx.execute("INSERT INTO recognition_learning_fit_review(scope,feature_version,context_key,generation)
                VALUES(?1,?2,?3,1) ON CONFLICT(scope,feature_version,context_key)
                DO UPDATE SET generation=generation+1",params![scope,FEATURE_VERSION,key])?;
        }
    }
    if old==new{return Ok(false);}
    // Keep unchanged facts and totals intact; only apply the sorted diff.
    let key=|f:&Fact|(f.0.clone(),f.1.clone(),f.2.clone(),f.3.clone());
    let previous=old.iter().map(|f|(key(f),f.4)).collect::<BTreeMap<_,_>>();
    let next=new.iter().map(|f|(key(f),f.4)).collect::<BTreeMap<_,_>>();
    if !new.is_empty()&&old.is_empty(){
        tx.execute("INSERT INTO recognition_learning_orders VALUES(?1,?2,?3)",params![scope,FEATURE_VERSION,id])?;
    }
    for ((family,k,metric,candidate),n) in &previous{
        if next.get(&(family.clone(),k.clone(),metric.clone(),candidate.clone()))==Some(n){continue;}
        let changed=tx.execute("UPDATE recognition_learning_totals SET amount=amount-?7
            WHERE scope=?1 AND feature_version=?2 AND family=?3 AND context_key=?4 AND metric=?5 AND candidate=?6 AND amount>=?7",
            params![scope,FEATURE_VERSION,family,k,metric,candidate,n])?;
        if changed!=1{return Err("기존 학습 합계 불일치: 갱신을 중단했습니다.".into());}
        tx.execute("DELETE FROM recognition_learning_facts WHERE scope=?1 AND feature_version=?2 AND order_id=?3
            AND family=?4 AND context_key=?5 AND metric=?6 AND candidate=?7",
            params![scope,FEATURE_VERSION,id,family,k,metric,candidate])?;
        tx.execute("DELETE FROM recognition_learning_totals WHERE scope=?1 AND feature_version=?2
            AND family=?3 AND context_key=?4 AND metric=?5 AND candidate=?6 AND amount=0",
            params![scope,FEATURE_VERSION,family,k,metric,candidate])?;
    }
    for ((family,k,metric,candidate),n) in &next{
        if previous.get(&(family.clone(),k.clone(),metric.clone(),candidate.clone()))==Some(n){continue;}
        tx.execute("INSERT INTO recognition_learning_facts VALUES(?1,?2,?3,?4,?5,?6,?7,?8)",
            params![scope,FEATURE_VERSION,id,family,k,metric,candidate,n])?;
        tx.execute("INSERT INTO recognition_learning_totals VALUES(?1,?2,?3,?4,?5,?6,?7)
            ON CONFLICT(scope,feature_version,family,context_key,metric,candidate) DO UPDATE SET amount=amount+excluded.amount",
            params![scope,FEATURE_VERSION,family,k,metric,candidate,n])?;
    }
    if new.is_empty(){
        tx.execute("DELETE FROM recognition_learning_orders WHERE scope=?1 AND feature_version=?2 AND order_id=?3",
            params![scope,FEATURE_VERSION,id])?;
    }
    Ok(true)
}

// Hash the exact input to the contribution engine, including full audit
// event bodies and lifecycle state. Streaming avoids a second JSON buffer.
// Never persist the document or its personal values in this cache.
pub(super) fn fingerprint(order:&Value)->Result<String,String>{
    struct HashWriter(Sha256);
    impl std::io::Write for HashWriter{
        fn write(&mut self,buf:&[u8])->std::io::Result<usize>{
            self.0.update(buf);Ok(buf.len())
        }
        fn flush(&mut self)->std::io::Result<()>{Ok(())}
    }
    let mut writer=HashWriter(Sha256::new());
    writer.0.update(b"bando-recognition-contribution\0");
    writer.0.update(FEATURE_VERSION.to_le_bytes());
    writer.0.update(CONTRIBUTION_VERSION.to_le_bytes());
    serde_json::to_writer(&mut writer,order).map_err(|_|"학습 입력 지문 생성 실패")?;
    Ok(format!("{:x}",writer.0.finalize()))
}

fn fact_proof(facts:&[Fact])->Result<String,String>{
    // Preserve the exact v1 JSON byte stream without allocating its
    // complete serialized copy for each verified order.
    struct HashWriter(Sha256);
    impl std::io::Write for HashWriter{
        fn write(&mut self,buf:&[u8])->std::io::Result<usize>{
            self.0.update(buf);Ok(buf.len())
        }
        fn flush(&mut self)->std::io::Result<()>{Ok(())}
    }
    let mut writer=HashWriter(Sha256::new());
    writer.0.update(b"bando-learning-facts-v1\0");
    serde_json::to_writer(&mut writer,facts).map_err(|_|"학습 기여 지문 생성 실패")?;
    Ok(format!("{:x}",writer.0.finalize()))
}

pub(super) fn cached_count(tx:&Transaction<'_>,scope:&str,id:&str,digest:&str)->Result<Option<i64>,LearningError>{
    Ok(verified_facts(tx,scope,id,digest)?.map(|f|f.len() as i64))
}
pub(super) fn verified_facts(tx:&Transaction<'_>,scope:&str,id:&str,digest:&str)->Result<Option<VerifiedFacts>,LearningError>{
    let count:Option<i64>=tx.query_row("SELECT fact_count FROM recognition_learning_fingerprints
        WHERE scope=?1 AND feature_version=?2 AND order_id=?3 AND contribution_version=?4 AND fingerprint=?5
        AND NOT EXISTS(SELECT 1 FROM recognition_learning_pending
            WHERE scope=?1 AND feature_version=?2 AND order_id=?3)",
        params![scope,FEATURE_VERSION,id,CONTRIBUTION_VERSION,digest],|r|r.get(0))
        .optional().map_err(LearningError::order_row)?;
    let Some(expected)=count else{return Ok(None);};
    // A missing ledger/facts row must not be hidden by a cached digest.
    let has_order:i64=tx.query_row("SELECT count(*) FROM recognition_learning_orders
        WHERE scope=?1 AND feature_version=?2 AND order_id=?3",
        params![scope,FEATURE_VERSION,id],|r|r.get(0))?;
    let facts=existing(tx,scope,id)?;
    if expected!=facts.len() as i64 || has_order!=i64::from(expected>0){
        return Err("학습 지문과 기여 원장이 불일치합니다.".into());
    }
    let proof:Option<String>=tx.query_row("SELECT digest FROM recognition_learning_fact_proofs
        WHERE scope=?1 AND feature_version=?2 AND order_id=?3",
        params![scope,FEATURE_VERSION,id],|r|r.get(0)).optional().map_err(LearningError::order_row)?;
    // Earlier builds have no proof. Re-project from the authoritative
    // source rather than blessing the existing derived facts.
    let Some(proof)=proof else{return Ok(None);};
    if fact_proof(&facts)?!=proof{
        return Err("학습 기여량 내용 지문 불일치".into());
    }
    Ok(Some(VerifiedFacts(facts)))
}

fn save_fingerprint(tx:&Transaction<'_>,scope:&str,id:&str,digest:&str,facts:&[Fact])->Result<String,LearningError>{
    let proof=fact_proof(facts)?;
    tx.execute("INSERT INTO recognition_learning_fingerprints VALUES(?1,?2,?3,?4,?5,?6)
        ON CONFLICT(scope,feature_version,order_id) DO UPDATE SET
        contribution_version=excluded.contribution_version,fingerprint=excluded.fingerprint,fact_count=excluded.fact_count",
        params![scope,FEATURE_VERSION,id,CONTRIBUTION_VERSION,digest,facts.len() as i64])?;
    tx.execute("INSERT INTO recognition_learning_fact_proofs VALUES(?1,?2,?3,?4)
        ON CONFLICT(scope,feature_version,order_id) DO UPDATE SET digest=excluded.digest",
        params![scope,FEATURE_VERSION,id,&proof])?;
    Ok(proof)
}

// Recovery must also discover a committed order whose pending marker was
// never written, and a removed order whose old contribution still exists.
// Scope and feature version remain the same as the delta writer.
pub(super) fn tracked_order_ids(tx:&Transaction<'_>,scope:&str)->Result<BTreeSet<String>,String>{
    let mut stmt=tx.prepare("SELECT order_id FROM recognition_learning_fingerprints
        WHERE scope=?1 AND feature_version=?2
        UNION SELECT order_id FROM recognition_learning_pending
        WHERE scope=?1 AND feature_version=?2
        UNION SELECT order_id FROM recognition_learning_orders
        WHERE scope=?1 AND feature_version=?2").map_err(|e|e.to_string())?;
    let rows=stmt.query_map(params![scope,FEATURE_VERSION],|r|r.get::<_,String>(0))
        .map_err(|e|e.to_string())?;
    rows.collect::<Result<BTreeSet<_>,_>>().map_err(|e|e.to_string())
}

fn clear_pending(tx:&Transaction<'_>,scope:&str,id:&str)->Result<(),LearningError>{
    tx.execute("DELETE FROM recognition_learning_pending WHERE scope=?1 AND feature_version=?2 AND order_id=?3",
        params![scope,FEATURE_VERSION,id])?;
    Ok(())
}

pub(super) fn mark_pending(tx:&Transaction<'_>,scope:&str,id:&str)->Result<(),String>{
    tx.execute("INSERT OR IGNORE INTO recognition_learning_pending VALUES(?1,?2,?3)",
        params![scope,FEATURE_VERSION,id]).map_err(|e|e.to_string())?;
    Ok(())
}

/// Only derived records are removed. If a damaged total cannot be safely
/// decremented, the caller rolls back this revocation but keeps the pending
/// marker committed separately; the scope is not eligible for activation.
pub(super) fn revoke_pending(tx:&Transaction<'_>,scope:&str,id:&str)->Result<(),String>{
    let old=existing(tx,scope,id)?;
    if !old.is_empty(){
        let proof:Option<String>=tx.query_row("SELECT digest FROM recognition_learning_fact_proofs
            WHERE scope=?1 AND feature_version=?2 AND order_id=?3",
            params![scope,FEATURE_VERSION,id],|r|r.get(0)).optional().map_err(|e|e.to_string())?;
        if proof.as_deref()!=Some(fact_proof(&old)?.as_str()){
            return Err("손상된 기여량은 안전하게 차감할 수 없습니다.".into());
        }
    }
    replace(tx,scope,id,&[],true)?;
    tx.execute("DELETE FROM recognition_learning_fingerprints WHERE scope=?1 AND feature_version=?2 AND order_id=?3",
        params![scope,FEATURE_VERSION,id]).map_err(|e|e.to_string())?;
    Ok(())
}


// The old diff writer is authoritative. No append-only duplicate votes:
// each confirmed order replaces its prior contribution in a transaction.
pub(super) struct Prepared{
    id:String,
    digest:String,
    facts:Vec<Fact>,
}
pub(super) fn prepare_order(order:&Value,report:&Value)->Result<Prepared,String>{
    let id=order["id"].as_str().filter(|v|!v.is_empty()).ok_or("학습 주문 ID 누락")?;
    let facts=facts(report)?;
    for (_,key,_,_,_) in &facts{
        let v:Value=serde_json::from_str(key).map_err(|_|"패턴 키 형식 오류")?;
        if !matches!(v["pattern"]["version"].as_u64(),Some(1|2|3))||
            !v["pattern"]["roles"].is_array(){
            return Err("독립 패턴 키 누락".into());
        }
    }
    Ok(Prepared{id:id.to_owned(),digest:fingerprint(order)?,facts})
}
pub(super) fn apply(tx:&Transaction<'_>,scope:&str,prepared:&Prepared)->Result<(),LearningError>{
    apply_inner(tx,scope,prepared,false)
}
pub(super) fn apply_with_source(tx:&Transaction<'_>,scope:&str,prepared:&Prepared,recovered:bool)->Result<(),LearningError>{
    apply_inner(tx,scope,prepared,recovered)
}
fn apply_inner(tx:&Transaction<'_>,scope:&str,prepared:&Prepared,recovered:bool)->Result<(),LearningError>{
    let prior:Option<(String,i64)>=tx.query_row("SELECT fingerprint,contribution_version
        FROM recognition_learning_fingerprints WHERE scope=?1 AND feature_version=?2 AND order_id=?3",
        params![scope,FEATURE_VERSION,&prepared.id],|r|Ok((r.get(0)?,r.get(1)?)))
        .optional().map_err(LearningError::order_row)?;
    // An unchanged, verified contribution is not a new review request.
    // Recovery can also restore eligibility with the same fingerprint:
    // use the existing proof and pending marker before clearing it.
    let source_changed=prior.as_ref().is_none_or(|(digest,version)|digest!=&prepared.digest||*version!=CONTRIBUTION_VERSION);
    replace(tx,scope,&prepared.id,&prepared.facts,source_changed||recovered)?;
    save_fingerprint(tx,scope,&prepared.id,&prepared.digest,&prepared.facts)?;
    clear_pending(tx,scope,&prepared.id)?;
    Ok(())
}
// A generation is a durable notification, not the identity of fit input.
pub(super) fn pending_fit_reviews(conn:&Connection,scope:&str)->Result<Vec<(String,i64)>,String>{
    let mut stmt=conn.prepare("SELECT context_key,generation FROM recognition_learning_fit_review
        WHERE scope=?1 AND feature_version=?2 AND generation<>completed ORDER BY context_key")
        .map_err(|e|e.to_string())?;
    let rows=stmt.query_map(params![scope,FEATURE_VERSION],|r|Ok((r.get(0)?,r.get(1)?)))
        .map_err(|e|e.to_string())?;
    rows.collect::<Result<Vec<_>,_>>().map_err(|e|e.to_string())
}
fn holdout_digest(holdout:&BTreeSet<String>)->Result<String,String>{
    Ok(format!("{:x}",Sha256::digest(serde_json::to_vec(holdout).map_err(|e|e.to_string())?)))
}
// Reserve before any candidate/holdout replay. A crash may retry the
// identical input; a different candidate cannot consume reserved holdout
// orders. Only hashes of order IDs and the input digest are persisted.
pub(super) fn reserve_fit_review(tx:&Transaction<'_>,scope:&str,key:&str,generation:i64,
    input:&str,holdout:&BTreeSet<String>,consume:bool)->Result<bool,String>{
    let row:Option<(i64,i64,Option<String>,Option<String>,String,Option<String>)>=tx.query_row(
        "SELECT generation,completed,last_input,reserved_input,used_holdout,reserved_holdout_digest
        FROM recognition_learning_fit_review WHERE scope=?1 AND feature_version=?2 AND context_key=?3",
        params![scope,FEATURE_VERSION,key],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?,r.get(5)?)))
        .optional().map_err(|e|e.to_string())?;
    let Some((current,completed,last,reserved,used,reserved_digest))=row else{return Err("적합 문맥 누락".into());};
    if current!=generation||completed==generation{return Err("적합 입력 변경 또는 처리 완료".into());}
    if last.as_deref()==Some(input){return Ok(false);}
    let mut used:BTreeSet<String>=serde_json::from_str(&used).map_err(|_|"검증 소비 기록 손상")?;
    if reserved.as_deref()==Some(input){
        let Some(prior)=reserved_digest else{return Ok(false);};
        // Empty preflight asks only whether fitting may proceed. The
        // actual consuming call must prove the exact previously reserved set.
        if !consume&&holdout.is_empty(){return Ok(true);}
        return Ok(prior==holdout_digest(holdout)?&&holdout.is_subset(&used));
    }
    if holdout.iter().any(|id|used.contains(id)){return Ok(false);}
    if !consume{return Ok(true);}
    let digest=holdout_digest(holdout)?;
    used.extend(holdout.iter().cloned());
    let encoded=serde_json::to_string(&used).map_err(|e|e.to_string())?;
    tx.execute("UPDATE recognition_learning_fit_review SET reserved_input=?4,used_holdout=?5,reserved_holdout_digest=?6
        WHERE scope=?1 AND feature_version=?2 AND context_key=?3",
        params![scope,FEATURE_VERSION,key,input,encoded,digest]).map_err(|e|e.to_string())?;
    Ok(true)
}
pub(super) fn finish_fit_review(tx:&Transaction<'_>,scope:&str,key:&str,generation:i64,
    result:&Value)->Result<(),String>{
    finish_bound_fit_review(tx,scope,key,generation,result,None,None)
}
pub(super) fn finish_bound_fit_review(tx:&Transaction<'_>,scope:&str,key:&str,generation:i64,
    result:&Value,approval:Option<&super::AuthorizedFit>,_source:Option<&Value>)->Result<(),String>{
    let completed_input=result["automaticReviewInput"].as_str();
    // Diagnostic-only, never an approved profile or active weight.
    if result["probability"]["approved"]!=false||result["probability"]["activeBlendWeight"]!=0.0
        ||result["probability"]["eligibleForAutomaticDecision"]!=false{
        return Err("미승인 진단 결과 규격 오류".into());
    }
    // The native adapter has already validated actual member digests and
    // subset membership against this immutable candidate. Bind its full
    // reserved validation cohort to the durable reservation at completion.
    let candidate=&result["probability"]["approvalReview"]["frozenCandidate"];
    if !candidate.is_null(){
        let input=completed_input.ok_or("양수 후보 예약 입력 누락")?;
        if candidate["context"]!=serde_json::from_str::<Value>(key).map_err(|_|"승인 문맥 오류")?{
            return Err("양수 후보 예약 문맥 불일치".into());
        }
        let hashes=candidate["cohortOrderHashes"]["validation"].as_array().ok_or("양수 후보 예약 집단 누락")?;
        let holdout=hashes.iter().map(|v|v.as_str().filter(|s|s.len()==64&&s.bytes().all(|b|b.is_ascii_hexdigit())).map(str::to_owned))
            .collect::<Option<BTreeSet<_>>>().ok_or("양수 후보 예약 집단 규격 오류")?;
        if holdout.is_empty()||holdout.len()!=hashes.len(){
            return Err("양수 후보 예약 집단 규격 오류".into());
        }
        let row:Option<(Option<String>,String)>=tx.query_row(
            "SELECT reserved_holdout_digest,used_holdout FROM recognition_learning_fit_review
             WHERE scope=?1 AND feature_version=?2 AND context_key=?3 AND generation=?4 AND completed<>?4 AND reserved_input=?5",
            params![scope,FEATURE_VERSION,key,generation,input],|r|Ok((r.get(0)?,r.get(1)?)))
            .optional().map_err(|e|e.to_string())?;
        let Some((Some(digest),used))=row else{return Err("양수 후보 예약 증명 누락 또는 입력 변경".into());};
        let used:BTreeSet<String>=serde_json::from_str(&used).map_err(|_|"검증 소비 기록 손상")?;
        if digest!=holdout_digest(&holdout)?||!holdout.is_subset(&used){
            return Err("양수 후보 예약 집단 불일치".into());
        }
    }
    let diagnostic=serde_json::to_string(result).map_err(|e|e.to_string())?;
    let changed=tx.execute("UPDATE recognition_learning_fit_review
        SET completed=?4, last_input=CASE WHEN ?5 IS NULL THEN last_input ELSE ?5 END,
            diagnostic=CASE WHEN ?5 IS NULL AND last_input IS NOT NULL THEN diagnostic ELSE ?6 END
        WHERE scope=?1 AND feature_version=?2 AND context_key=?3 AND generation=?4 AND completed<>?4
            AND (?5 IS NULL OR reserved_input=?5)",
        params![scope,FEATURE_VERSION,key,generation,completed_input,diagnostic]).map_err(|e|e.to_string())?;
    if changed!=1{return Err("적합 결과 최신성 검증 실패".into());}
    if let Some(approval)=approval{
        let record=approval.record();
        if record["candidate"]["context"]!=serde_json::from_str::<Value>(key).map_err(|_|"승인 문맥 오류")?||
            record["contributionVersion"].as_i64()!=Some(CONTRIBUTION_VERSION)||
            record["input"].as_str()!=completed_input{return Err("승인 결과 경계 불일치".into());}
        prepare_approval(tx)?;
        let encoded=serde_json::to_string(record).map_err(|e|e.to_string())?;
        // authorized_fit prepared the actual selected reference in a read
        // snapshot; the adapter retains its audit version and business
        // revision through the final immediate transaction.
        let previous=approval.previous();
        tx.execute("INSERT INTO recognition_learning_approval(scope,feature_version,context_key,current,previous)
            VALUES(?1,?2,?3,?4,?5) ON CONFLICT(scope,feature_version,context_key)
            DO UPDATE SET current=excluded.current,previous=excluded.previous",
            params![scope,FEATURE_VERSION,key,encoded,previous]).map_err(|e|e.to_string())?;
    }
    Ok(())
}
// Reuse the sealed per-order contribution proof. This is not a claim that
// the historical source or authority has been independently established.
#[derive(Clone,Copy,PartialEq,Eq)]
pub(super) enum ApprovalEvidence{Valid,Held,Invalid}
pub(super) fn approval_input_state(tx:&Transaction<'_>,scope:&str,id:&str,proof:&Value,
    input:&Value,context:&Value)->Result<ApprovalEvidence,String>{
    let used=&proof["used"];
    if !crate::gateway::valid_used_order_evidence(used)||input["learningActive"]!=true{return Ok(ApprovalEvidence::Held);}
    let digest=fingerprint(input)?;
    let comparison=if proof["fingerprint"].as_str()==Some(digest.as_str()){None}else{
        crate::gateway::verify_used_order_evidence(input,proof)?
    };
    if comparison==Some(false){return Ok(ApprovalEvidence::Invalid);}
    // Independent evaluation did not consume candidate-order counts.
    // Its actual native observation witness and original input identity
    // are the evidence; a derived training ledger is not a prerequisite.
    if matches!(proof["cohort"].as_str(),Some("calibration"|"validation")){
        if !proof["proof"].is_null()||!used["trainingCounts"].is_null(){return Ok(ApprovalEvidence::Held);}
        return Ok(if proof["fingerprint"].as_str()==Some(digest.as_str())||comparison==Some(true){
            ApprovalEvidence::Valid
        }else{ApprovalEvidence::Held});
    }
    if proof["cohort"]!="training"{return Ok(ApprovalEvidence::Held);}
    let facts=match verified_facts(tx,scope,id,&digest){
        Ok(Some(facts))=>facts,Ok(None)=>return Ok(ApprovalEvidence::Held),
        Err(e) if !e.storage_failure()=>return Ok(ApprovalEvidence::Held),
        Err(e)=>return Err(e.into()),
    };
    approval_input_state_with_facts(proof,input,context,&digest,&facts,||Ok(comparison))
}
fn approval_input_state_with_facts(proof:&Value,input:&Value,context:&Value,digest:&str,facts:&VerifiedFacts,
    compare:impl FnOnce()->Result<Option<bool>,String>)->Result<ApprovalEvidence,String>{
    let used=&proof["used"];
    if !crate::gateway::valid_used_order_evidence(used)||input["learningActive"]!=true{return Ok(ApprovalEvidence::Held);}
    if proof["fingerprint"].as_str()==Some(digest){
        return Ok(if proof["proof"].as_str()==Some(facts.proof()?.as_str()){
            ApprovalEvidence::Valid
        }else{ApprovalEvidence::Held});
    }
    match compare(){
        Ok(Some(true))=>{},
        Ok(Some(false))=>return Ok(ApprovalEvidence::Invalid),
        _=>return Ok(ApprovalEvidence::Held),
    }
    if let Some(expected)=used["trainingCounts"].as_object(){
        let Some(current)=facts.candidate_orders(context)?else{return Ok(ApprovalEvidence::Held);};
        // Newly added unrelated candidate support does not revoke a
        // frozen policy. Every consumed contribution must still exist.
        for (metric,counts) in expected{
            let Some(counts)=counts.as_object()else{return Ok(ApprovalEvidence::Held);};
            if counts.iter().any(|(role,n)|current[metric.as_str()][role.as_str()]!=*n){
                return Ok(ApprovalEvidence::Held);
            }
        }
    }
    Ok(ApprovalEvidence::Valid)
}
pub(super) fn approved_slots(tx:&Transaction<'_>,scope:&str,key:&str)->Result<Option<[Option<String>;2]>,String>{
    if !approval_storage_exists(tx)?{return Ok(None);}
    let row:Option<(Option<String>,Option<String>)>=tx.query_row("SELECT current,previous FROM recognition_learning_approval
        WHERE scope=?1 AND feature_version=?2 AND context_key=?3",params![scope,FEATURE_VERSION,key],
        |r|Ok((r.get(0)?,r.get(1)?))).optional().map_err(|e|e.to_string())?;
    Ok(row.and_then(|(current,previous)|{
        if current.is_none()&&previous.is_none(){None}else{Some([current,previous])}
    }))
}
// Prepare only irreversible removals, outside the write transaction.
// The existing slot bytes are the CAS; no new approval history or index.
pub(super) struct ApprovalRevocation{key:String,current:bool,encoded:String,
    // Only an observation-based removal depends on this audit snapshot.
    // A proved workflow cancellation is independent of the derived ledger.
    audits:Option<Vec<(String,std::sync::Arc<Value>)>>}
pub(super) fn prepare_approval_revocations(tx:&Transaction<'_>,state:&Value,
    selected:&ApprovalReferences,delta:&BTreeMap<String,(Value,Option<Value>)>)->Result<(Vec<ApprovalRevocation>,usize),String>{
    let rows=&selected.rows;
    if rows.is_empty(){return Ok((Vec::new(),selected.held));}
    let Some(revision)=state["revision"].as_u64()else{return Err("승인 원본 개정 누락".into());};
    let mut references=BTreeMap::<&str,Vec<(usize,usize,&Value)>>::new();
    let mut invalid=BTreeMap::new();
    let mut deferred=selected.held;
    for (row,(_,records)) in rows.iter().enumerate(){
        for (slot,record) in records.iter().enumerate(){
            let Some((_,record))=record else{continue;};
            if !record["businessRevision"].as_u64().is_some_and(|v|v<=revision){deferred+=1;continue;}
            let Some(evidence)=record["evidence"].as_object()else{deferred+=1;continue;};
            for (order,proof) in evidence.iter().filter(|(order,_)|selected.orders.contains(*order)){
                if record["contributionVersion"].as_i64().is_some_and(|v|v!=CONTRIBUTION_VERSION){
                    invalid.insert((row,slot),None);break;
                }
                references.entry(order).or_default().push((row,slot,proof));
            }
        }
    }
    let ids=references.keys().copied().collect::<Vec<_>>();
    for (order_id,projection) in ids.iter().copied().zip(super::learning_orders(state,&ids,true)){
        let refs=&references[order_id];
        let mut remaining=Vec::new();
        for &(row,slot,proof) in refs{
            if invalid.get(&(row,slot)).is_some_and(Option::is_none){continue;}
            if rows[row].1[slot].as_ref().and_then(|(_,r)|r["businessRevision"].as_u64()).is_some_and(|v|v<revision)&&
                projection.approval_state(&proof["workflowBoundary"])==ApprovalEvidence::Invalid{
                invalid.insert((row,slot),None);
            }else{remaining.push((row,slot,proof));}
        }
        // Reuse an already-produced comparison for alternative proofs.
        // Do not perform a new comparison solely to collect redundant
        // proof for a slot whose invalidation is already established.
        if remaining.is_empty()||
            (delta.get(order_id).and_then(|(_,compared)|compared.as_ref()).is_none()&&
                remaining.iter().all(|(row,slot,_)|invalid.contains_key(&(*row,*slot)))){continue;}
        let proofs=remaining.iter().map(|(_,_,proof)|*proof).collect::<Vec<_>>();
        let mut recovered_input;
        let recovered_comparison;
        let (input,compared)=if let Some((input,Some(compared)))=delta.get(order_id){
            (input,compared)
        }else{
            // Reuse the current authority, including audit-only changes.
            recovered_input=projection.input();
            if recovered_input["learningActive"]!=true{deferred+=1;continue;}
            match super::attach_learning_audit(tx,&mut recovered_input){
                Ok(())=>{},
                Err(error) if !error.storage_failure()=>{eprintln!("승인 복구 근거 확인 보류: {error:?}");deferred+=1;continue;},
                Err(error)=>return Err(error.into()),
            }
            let digest=fingerprint(&recovered_input)?;
            if proofs.iter().all(|proof|proof["fingerprint"].as_str()==Some(digest.as_str())){continue;}
            recovered_comparison=match crate::gateway::compare_approval_observations(&recovered_input){
                Ok(value)=>value,
                Err(error)=>{eprintln!("승인 관측 근거 확인 보류: {error}");deferred+=1;continue;}
            };
            (&recovered_input,&recovered_comparison)
        };
        // Share one immutable audit snapshot per order across all slots.
        // Only allocate when an actual invalidation needs this evidence.
        let mut audit_snapshot=None;
        match crate::gateway::verify_used_order_evidence_many(input,compared,&proofs){
            Ok(results)=>for ((row,slot,_),comparison) in remaining.into_iter().zip(results){
                if comparison==Some(false){
                    let audits=invalid.entry((row,slot)).or_insert_with(||Some(Vec::new()));
                    if let Some(audits)=audits.as_mut(){
                        let snapshot=audit_snapshot.get_or_insert_with(||std::sync::Arc::new(input["recognitionAuditEvents"].clone()));
                        audits.push((order_id.to_owned(),std::sync::Arc::clone(snapshot)));
                    }
                }else if comparison.is_none()&&!invalid.contains_key(&(row,slot)){deferred+=1;}
            },
            Err(error)=>{eprintln!("승인 관측 근거 확인 보류: {error}");deferred+=1;},
        }
    }
    Ok((invalid.into_iter().filter_map(|((row,slot),audits)|{
        let (key,slots)=&rows[row];
        Some(ApprovalRevocation{key:key.clone(),current:slot==0,encoded:slots[slot].as_ref()?.0.clone(),audits})
    }).collect(),deferred))
}
// The caller already owns the audit writer. Resolve actual related audit
// freshness once per order before acquiring the business writer.
pub(super) fn verify_revocation_audits(tx:&Transaction<'_>,updates:&mut Vec<ApprovalRevocation>)->Result<usize,String>{
    let mut audits=BTreeMap::new();
    let mut keep=Vec::with_capacity(updates.len());
    for update in updates.iter(){
        let mut valid=update.audits.is_none();
        for (id,expected) in update.audits.iter().flatten(){
            // The alternatives are OR proofs. Resolve only until one
            // proves the removal, reusing prior reads within this transaction.
            let actual=match audits.entry(id.clone()){
                std::collections::btree_map::Entry::Occupied(e)=>e.into_mut(),
                std::collections::btree_map::Entry::Vacant(e)=>{
                    let value=match super::audit_events_for_order(tx,id){
                        Ok(events)=>Some(json!(events)),
                        Err(error) if !error.storage_failure()=>None,
                        Err(error)=>return Err(error.into()),
                    };
                    e.insert(value)
                }
            };
            if actual.as_ref()==Some(expected.as_ref()){valid=true;break;}
        }
        keep.push(valid);
    }
    let deferred=keep.iter().filter(|&&valid|!valid).count();
    let mut keep=keep.into_iter();
    updates.retain(|_|keep.next().unwrap_or(false));
    Ok(deferred)
}
pub(super) fn apply_approval_revocations(tx:&Transaction<'_>,scope:&str,updates:&[ApprovalRevocation])->Result<usize,String>{
    let mut deferred=0;
    for update in updates{
        let sql=if update.current{
            "UPDATE recognition_learning_approval SET current=NULL
                WHERE scope=?1 AND feature_version=?2 AND context_key=?3 AND current=?4"
        }else{
            "UPDATE recognition_learning_approval SET previous=NULL
                WHERE scope=?1 AND feature_version=?2 AND context_key=?3 AND previous=?4"
        };
        let changed=tx.execute(sql,params![scope,FEATURE_VERSION,update.key,update.encoded]).map_err(|e|e.to_string())?;
        if changed==0{
            // Inspect only the slot whose CAS missed. A malformed sibling
            // must not abort another independent revocation.
            let check=if update.current{
                "SELECT EXISTS(SELECT 1 FROM recognition_learning_approval
                    WHERE scope=?1 AND feature_version=?2 AND context_key=?3 AND current IS NOT NULL)"
            }else{
                "SELECT EXISTS(SELECT 1 FROM recognition_learning_approval
                    WHERE scope=?1 AND feature_version=?2 AND context_key=?3 AND previous IS NOT NULL)"
            };
            if tx.query_row(check,params![scope,FEATURE_VERSION,update.key],|r|r.get::<_,bool>(0)).map_err(|e|e.to_string())?{
                deferred+=1;
            }
        }
    }
    Ok(deferred)
}
// The comparison reads the exact contexts that must remain unchanged
// during a general replacement. The writer checks the same set.
pub(super) fn approved_client_ids(tx:&Transaction<'_>,scope:&str,pattern:&Value)->Result<Vec<String>,String>{
    if !approval_storage_exists(tx)?{return Ok(Vec::new());}
    let mut stmt=tx.prepare("SELECT DISTINCT json_extract(context_key,'$.client')
        FROM recognition_learning_approval
        WHERE scope=?1 AND feature_version=?2 AND COALESCE(current,previous) IS NOT NULL
        AND json_extract(context_key,'$.client') IS NOT NULL
        AND json_extract(context_key,'$.pattern')=json(?3)
        ORDER BY 1").map_err(|e|e.to_string())?;
    let rows=stmt.query_map(params![scope,FEATURE_VERSION,pattern.to_string()],|r|r.get::<_,String>(0))
        .map_err(|e|e.to_string())?;
    rows.collect::<Result<Vec<_>,_>>().map_err(|e|e.to_string())
}

pub(super) fn pattern_totals(conn:&Connection,scope:&str,pattern:&Value)->Result<Vec<Value>,String>{
    // A single statement observes pending, contribution versions,
    // facts and the cached aggregate in one SQLite read snapshot.
    // Check only the requested pattern; unrelated pending orders or
    // incompatible contributions do not invalidate other patterns.
    let mut stmt=conn.prepare("WITH
        matching AS (
            SELECT f.* FROM recognition_learning_facts f
            WHERE f.scope=?1 AND f.feature_version=?2
            AND json_extract(f.context_key,'$.pattern')=json(?3)
        ), expected AS (
            SELECT family,context_key,metric,candidate,SUM(amount) AS amount
            FROM matching GROUP BY family,context_key,metric,candidate
        ), stored AS (
            SELECT family,context_key,metric,candidate,amount
            FROM recognition_learning_totals WHERE scope=?1 AND feature_version=?2
            AND json_extract(context_key,'$.pattern')=json(?3)
        ), validation AS (
            SELECT CASE
                WHEN EXISTS(SELECT 1 FROM matching f JOIN recognition_learning_pending p
                    USING(scope,feature_version,order_id)) THEN 1
                WHEN EXISTS(SELECT 1 FROM matching f
                    LEFT JOIN recognition_learning_fingerprints v USING(scope,feature_version,order_id)
                    LEFT JOIN recognition_learning_fact_proofs p USING(scope,feature_version,order_id)
                    WHERE v.contribution_version IS NULL OR v.contribution_version<>?4
                        OR p.digest IS NULL) THEN 2
                WHEN EXISTS(SELECT * FROM expected EXCEPT SELECT * FROM stored)
                  OR EXISTS(SELECT * FROM stored EXCEPT SELECT * FROM expected) THEN 3
                ELSE 0 END AS problem
        )
        SELECT problem,context_key,metric,candidate,amount
        FROM validation LEFT JOIN stored ON problem=0
        ORDER BY context_key,metric,candidate,family").map_err(|e|e.to_string())?;
    let mut rows=stmt.query(params![scope,FEATURE_VERSION,pattern.to_string(),CONTRIBUTION_VERSION])
        .map_err(|e|e.to_string())?;
    let mut out=Vec::new();
    while let Some(row)=rows.next().map_err(|e|e.to_string())?{
        let problem:i64=row.get(0).map_err(|e|e.to_string())?;
        match problem{
            1=>return Err("학습 기여량 갱신 대기: 해당 패턴 통계 사용 보류".into()),
            2=>return Err("학습 기여량 규격 또는 증명 불일치: 해당 패턴 통계 사용 보류".into()),
            3=>return Err("학습 합계 불일치: 해당 패턴 통계 사용 보류".into()),
            _=>{}
        }
        let key:Option<String>=row.get(1).map_err(|e|e.to_string())?;
        if let Some(key)=key{
            out.push(json!({"key":key,"metric":row.get::<_,String>(2).map_err(|e|e.to_string())?,
                "candidate":row.get::<_,String>(3).map_err(|e|e.to_string())?,
                "amount":row.get::<_,i64>(4).map_err(|e|e.to_string())?}));
        }
    }
    Ok(out)
}
#[cfg(test)]
mod pattern_learning_ledger_tests{
    use super::*;
    fn prepared(id:&str,role:u16,amount:i64)->Prepared{
        let key=json!({"pattern":{"version":1,"roles":[role]},"task":"type","feature":null,"client":null}).to_string();
        let facts=if amount>0{vec![("fieldContextStatistics".into(),key,"weakCandidates".into(),"name".into(),amount)]}else{vec![]};
        Prepared{id:id.into(),digest:format!("{:064x}",amount),facts}
    }
    #[test]
    fn revocation_audit_stops_after_an_independent_valid_proof(){
        let mut conn=Connection::open_in_memory().unwrap();
        prepare(&conn).unwrap();
        // A selected bad row causes a real SQL execution error in this
        // isolated fixture; a good order is independently readable.
        conn.execute_batch("CREATE TABLE audit_fixture(id TEXT,order_id TEXT);
            INSERT INTO audit_fixture VALUES('g','good'),('b','bad');
            CREATE VIEW reception_edit_audit AS SELECT id,order_id,'' AS source_raw,
                CASE WHEN order_id='bad' THEN json_extract('invalid-json','
        let mut conn=Connection::open_in_memory().unwrap();
        prepare(&conn).unwrap();
        let tx=conn.transaction().unwrap();
        prepare_approval(&tx).unwrap();
        tx.execute("INSERT INTO recognition_learning_approval(scope,feature_version,context_key,current,previous)
            VALUES('db',?1,'empty',NULL,X'01'),('db',?1,'changed','new',X'01'),('db',?1,'independent','old',NULL)",
            [FEATURE_VERSION]).unwrap();
        let updates=["empty","changed","independent"].into_iter().map(|key|
            ApprovalRevocation{key:key.into(),current:true,encoded:"old".into(),audits:None}).collect::<Vec<_>>();
        assert_eq!(apply_approval_revocations(&tx,"db",&updates).unwrap(),1);
        assert_eq!(approved_slots(&tx,"db","independent").unwrap(),None);
        let retained:String=tx.query_row("SELECT current FROM recognition_learning_approval WHERE context_key='changed'",
            [],|r|r.get(0)).unwrap();
        assert_eq!(retained,"new");
        tx.commit().unwrap();
    }
    #[test]
    fn positive_diagnostic_finish_checks_durable_reservation_before_mutation(){
        let mut conn=Connection::open_in_memory().unwrap();
        prepare(&conn).unwrap();
        let mut order=prepared("a",1,1);
        order.facts[0].2="weakCandidateOrders".into();
        let key=&order.facts[0].1;
        let tx=conn.transaction().unwrap();
        apply(&tx,"db",&order).unwrap();
        let a="a".repeat(64);let b="b".repeat(64);
        let holdout=BTreeSet::from([a.clone(),b.clone()]);
        assert!(reserve_fit_review(&tx,"db",key,1,"input",&holdout,true).unwrap());
        // This is a storage-boundary fixture, not an actual fit or approval.
        let result=json!({"automaticReviewInput":"input","probability":{"approved":false,
            "activeBlendWeight":0.0,"eligibleForAutomaticDecision":false,
            "approvalReview":{"frozenCandidate":{"context":serde_json::from_str::<Value>(key).unwrap(),
                "cohortOrderHashes":{"validation":holdout}}}}});
        let mut wrong=result.clone();
        wrong["probability"]["approvalReview"]["frozenCandidate"]["cohortOrderHashes"]["validation"]=json!([a]);
        assert!(finish_fit_review(&tx,"db",key,1,&wrong).is_err());
        assert!(finish_fit_review(&tx,"db",key,2,&result).is_err());
        tx.execute("UPDATE recognition_learning_fit_review SET reserved_holdout_digest=NULL WHERE context_key=?1",[key]).unwrap();
        assert!(finish_fit_review(&tx,"db",key,1,&result).is_err());
        tx.execute("UPDATE recognition_learning_fit_review SET reserved_holdout_digest=?2,used_holdout='[]' WHERE context_key=?1",
            params![key,holdout_digest(&holdout).unwrap()]).unwrap();
        assert!(finish_fit_review(&tx,"db",key,1,&result).is_err());
        let (completed,diagnostic):(i64,Option<String>)=tx.query_row(
            "SELECT completed,diagnostic FROM recognition_learning_fit_review WHERE context_key=?1",[key],
            |r|Ok((r.get(0)?,r.get(1)?))).unwrap();
        assert_eq!((completed,diagnostic),(0,None));
        tx.execute("UPDATE recognition_learning_fit_review SET used_holdout=?2 WHERE context_key=?1",
            params![key,serde_json::to_string(&holdout).unwrap()]).unwrap();
        finish_fit_review(&tx,"db",key,1,&result).unwrap();
        assert!(finish_fit_review(&tx,"db",key,1,&result).is_err());
        assert!(!approval_storage_exists(&tx).unwrap());
        tx.commit().unwrap();
    }
    #[test]
    fn legacy_reservation_migration_preserves_consumption_without_proving_retry(){
        let mut conn=Connection::open_in_memory().unwrap();
        conn.execute_batch("CREATE TABLE recognition_learning_fit_review(
            scope TEXT NOT NULL,feature_version INTEGER NOT NULL,context_key TEXT NOT NULL,
            generation INTEGER NOT NULL,completed INTEGER NOT NULL DEFAULT 0,
            last_input TEXT,reserved_input TEXT,used_holdout TEXT NOT NULL DEFAULT '[]',
            diagnostic TEXT,PRIMARY KEY(scope,feature_version,context_key));").unwrap();
        let used=BTreeSet::from(["old-order".to_owned()]);
        conn.execute("INSERT INTO recognition_learning_fit_review
            (scope,feature_version,context_key,generation,reserved_input,used_holdout)
            VALUES('db',?1,'context',1,'old-input',?2)",
            params![FEATURE_VERSION,serde_json::to_string(&used).unwrap()]).unwrap();
        prepare(&conn).unwrap();
        prepare(&conn).unwrap();
        let tx=conn.transaction().unwrap();
        assert!(!reserve_fit_review(&tx,"db","context",1,"old-input",&used,true).unwrap());
        assert!(!reserve_fit_review(&tx,"db","context",1,"new-input",&used,true).unwrap());
        let fresh=BTreeSet::from(["new-order".to_owned()]);
        assert!(reserve_fit_review(&tx,"db","context",1,"new-input",&fresh,true).unwrap());
        let stored:String=tx.query_row("SELECT used_holdout FROM recognition_learning_fit_review
            WHERE scope='db' AND context_key='context'",[],|r|r.get(0)).unwrap();
        assert_eq!(serde_json::from_str::<BTreeSet<String>>(&stored).unwrap(),
            BTreeSet::from(["old-order".to_owned(),"new-order".to_owned()]));
        tx.commit().unwrap();
    }
    #[test]
    fn approval_reference_errors_do_not_block_independent_workflow_retraction(){
        let mut conn=Connection::open_in_memory().unwrap();
        prepare(&conn).unwrap();
        let tx=conn.transaction().unwrap();
        let empty=approval_references(&tx,"db",None).unwrap();
        let (updates,held)=prepare_approval_revocations(&tx,&json!({}),&empty,&BTreeMap::new()).unwrap();
        assert!(updates.is_empty()&&held==0);
        // Isolated storage/retraction fixture only; no native approval or
        // operational authority is created by these synthetic rows.
        prepare_approval(&tx).unwrap();
        let record=json!({"businessRevision":1,"contributionVersion":CONTRIBUTION_VERSION,
            "evidence":{"a":{"workflowBoundary":{}}}}).to_string();
        tx.execute("INSERT INTO recognition_learning_approval(scope,feature_version,context_key,current,previous)
            VALUES(?1,?2,'mixed','{broken',?3)",params!["db",FEATURE_VERSION,record]).unwrap();
        tx.execute("INSERT INTO recognition_learning_approval(scope,feature_version,context_key,current)
            VALUES(?1,?2,'unknown','{}')",params!["db",FEATURE_VERSION]).unwrap();
        tx.execute("INSERT INTO recognition_learning_approval(scope,feature_version,context_key,current)
            VALUES(?1,?2,X'01',?3)",params!["db",FEATURE_VERSION,record]).unwrap();
        let selected=approval_references(&tx,"db",Some(&["a".to_owned()])).unwrap();
        assert_eq!(selected.held,3);
        assert_eq!(selected.orders,BTreeSet::from(["a".to_owned()]));
        assert!(prepare_approval_revocations(&tx,&json!({}),&selected,&BTreeMap::new()).is_err());
        let state=json!({"revision":2,"orders":[{"id":"a","deletedAt":"2026-01-01T00:00:00Z"}],
            "workflow":{"shipments":[],"groups":[],"events":[]}});
        let (mut updates,held)=prepare_approval_revocations(&tx,&state,&selected,&BTreeMap::new()).unwrap();
        assert_eq!(held,3);
        assert_eq!(updates.len(),1);
        assert_eq!(verify_revocation_audits(&tx,&mut updates).unwrap(),0);
        assert_eq!(apply_approval_revocations(&tx,"db",&updates).unwrap(),0);
        assert_eq!(approved_slots(&tx,"db","mixed").unwrap(),Some([Some("{broken".into()),None]));
        assert_eq!(approved_slots(&tx,"db","unknown").unwrap(),Some([Some("{}".into()),None]));
        tx.rollback().unwrap();
    }
    #[test]
    fn unchanged_or_replacement_rejects_corrupt_affected_aggregate(){
        let mut conn=Connection::open_in_memory().unwrap();
        prepare(&conn).unwrap();
        prepare(&conn).unwrap();
        let a=prepared("a",1,2);let b=prepared("b",1,3);let other=prepared("c",2,4);
        let tx=conn.transaction().unwrap();
        for p in [&a,&b,&other]{apply(&tx,"db",p).unwrap();}
        assert!(!approval_storage_exists(&tx).unwrap());
        tx.commit().unwrap();
        prepare(&conn).unwrap();
        // The stored sum exceeds either contributor: the old >= check
        // would accept it, including the identical-contribution path.
        conn.execute("UPDATE recognition_learning_totals SET amount=6
            WHERE context_key=?1",params![&a.facts[0].1]).unwrap();
        let tx=conn.transaction().unwrap();
        assert!(apply(&tx,"db",&a).is_err());
        assert!(apply(&tx,"db",&prepared("a",1,7)).is_err());
        assert_eq!(existing(&tx,"db","a").unwrap(),a.facts);
        tx.rollback().unwrap();
        assert!(pattern_totals(&conn,"db",&json!({"version":1,"roles":[1]})).is_err());
        assert_eq!(pattern_totals(&conn,"db",&json!({"version":1,"roles":[2]})).unwrap()[0]["amount"],4);
        conn.execute("DELETE FROM recognition_learning_totals WHERE context_key=?1",
            params![&a.facts[0].1]).unwrap();
        let tx=conn.transaction().unwrap();
        assert!(apply(&tx,"db",&a).is_err());
        tx.rollback().unwrap();
    }
    #[test]
    fn pattern_read_rejects_mixed_contribution_versions_without_global_veto(){
        let mut conn=Connection::open_in_memory().unwrap();
        prepare(&conn).unwrap();
        let a=prepared("a",1,2);let b=prepared("b",1,3);let c=prepared("c",2,4);
        let tx=conn.transaction().unwrap();
        for p in [&a,&b,&c]{apply(&tx,"db",p).unwrap();}
        tx.commit().unwrap();
        conn.execute("UPDATE recognition_learning_fingerprints SET contribution_version=?1 WHERE order_id='b'",
            params![CONTRIBUTION_VERSION-1]).unwrap();
        assert!(pattern_totals(&conn,"db",&json!({"version":1,"roles":[1]})).is_err());
        assert_eq!(pattern_totals(&conn,"db",&json!({"version":1,"roles":[2]})).unwrap()[0]["amount"],4);
        let tx=conn.transaction().unwrap();
        apply(&tx,"db",&b).unwrap();tx.commit().unwrap();
        assert_eq!(pattern_totals(&conn,"db",&json!({"version":1,"roles":[1]})).unwrap()[0]["amount"],5);
    }
    #[test]
    fn verified_candidate_orders_only_return_the_requested_context(){
        let mut conn=Connection::open_in_memory().unwrap();
        prepare(&conn).unwrap();
        let key=json!({"pattern":{"version":1,"roles":[1]},"task":"recipient_ownership",
            "feature":{"sourceKind":"address"},"client":null});
        let mut other=key.clone();other["client"]=json!("other");
        let mut order=prepared("a",1,2);
        order.facts=vec![
            ("fieldContextStatistics".into(),key.to_string(),"weakCandidateOrders".into(),"previous".into(),1),
            ("fieldContextStatistics".into(),other.to_string(),"weakCandidateOrders".into(),"next".into(),1),
        ];
        order.facts.sort();
        let tx=conn.transaction().unwrap();
        apply(&tx,"db",&order).unwrap();tx.commit().unwrap();
        let tx=conn.transaction().unwrap();
        let facts=verified_facts(&tx,"db","a",&order.digest).unwrap().unwrap();
        let counts=facts.candidate_orders(&key).unwrap().unwrap();
        assert_eq!(counts["weakCandidateOrders"],json!({"previous":1}));
        assert!(verified_facts(&tx,"other-db","a",&order.digest).unwrap().is_none());
        assert!(verified_facts(&tx,"db","a","changed").unwrap().is_none());
        mark_pending(&tx,"db","a").unwrap();
        assert!(verified_facts(&tx,"db","a",&order.digest).unwrap().is_none());
        tx.rollback().unwrap();
        // Exercise the existing writer and durable review transaction.
        let mut type_order=prepared("type-a",1,1);
        type_order.facts[0].2="weakCandidateOrders".into();
        let context=type_order.facts[0].1.clone();
        let tx=conn.transaction().unwrap();
        apply(&tx,"db",&type_order).unwrap();tx.commit().unwrap();
        assert_eq!(pending_fit_reviews(&conn,"db").unwrap(),vec![(context.clone(),1)]);
        let tx=conn.transaction().unwrap();
        apply(&tx,"db",&type_order).unwrap();tx.commit().unwrap();
        assert_eq!(pending_fit_reviews(&conn,"db").unwrap(),vec![(context.clone(),1)]);
        let holdout=BTreeSet::from(["held".to_owned()]);
        let tx=conn.transaction().unwrap();
        assert!(reserve_fit_review(&tx,"db",&context,1,"first",&holdout,false).unwrap());
        let preflight:(Option<String>,String)=tx.query_row("SELECT reserved_input,used_holdout FROM recognition_learning_fit_review
            WHERE scope='db' AND context_key=?1",params![&context],|r|Ok((r.get(0)?,r.get(1)?))).unwrap();
        assert!(preflight.0.is_none());
        assert_eq!(preflight.1,"[]");
        assert!(reserve_fit_review(&tx,"db",&context,1,"first",&holdout,true).unwrap());
        tx.commit().unwrap();
        let tx=conn.transaction().unwrap();
        assert!(!reserve_fit_review(&tx,"db",&context,1,"different",&holdout,true).unwrap());
        assert!(reserve_fit_review(&tx,"db",&context,1,"first",&holdout,true).unwrap());
        assert!(reserve_fit_review(&tx,"db",&context,1,"first",&BTreeSet::new(),false).unwrap());
        let changed=BTreeSet::from(["held".to_owned(),"new".to_owned()]);
        assert!(!reserve_fit_review(&tx,"db",&context,1,"first",&changed,false).unwrap());
        assert!(!reserve_fit_review(&tx,"db",&context,1,"first",&changed,true).unwrap());
        assert!(!reserve_fit_review(&tx,"db",&context,1,"first",&BTreeSet::new(),true).unwrap());
        tx.execute("UPDATE recognition_learning_fit_review SET reserved_holdout_digest=NULL WHERE scope='db' AND context_key=?1",[&context]).unwrap();
        assert!(!reserve_fit_review(&tx,"db",&context,1,"first",&holdout,true).unwrap());
        assert!(!reserve_fit_review(&tx,"db",&context,1,"first",&BTreeSet::new(),false).unwrap());
        let used:String=tx.query_row("SELECT used_holdout FROM recognition_learning_fit_review WHERE scope='db' AND context_key=?1",[&context],|r|r.get(0)).unwrap();
        assert_eq!(serde_json::from_str::<BTreeSet<String>>(&used).unwrap(),holdout);
        let result=json!({"automaticReviewInput":"first","probability":{"approved":false,
            "activeBlendWeight":0.0,"eligibleForAutomaticDecision":false}});
        finish_fit_review(&tx,"db",&context,1,&result).unwrap();
        tx.commit().unwrap();
        assert!(pending_fit_reviews(&conn,"db").unwrap().is_empty());
        let tx=conn.transaction().unwrap();
        type_order.digest="a".repeat(64);
        apply(&tx,"db",&type_order).unwrap();tx.commit().unwrap();
        assert_eq!(pending_fit_reviews(&conn,"db").unwrap(),vec![(context.clone(),2)]);
        let tx=conn.transaction().unwrap();
        assert!(!reserve_fit_review(&tx,"db",&context,2,"first",&holdout,false).unwrap());
        assert!(!reserve_fit_review(&tx,"db",&context,2,"different",&holdout,false).unwrap());
        assert!(!reserve_fit_review(&tx,"db",&context,2,"first",&holdout,true).unwrap());
        assert!(!reserve_fit_review(&tx,"db",&context,2,"different",&holdout,true).unwrap());
        let blocked=json!({"probability":{"approved":false,"activeBlendWeight":0.0,
            "eligibleForAutomaticDecision":false}});
        finish_fit_review(&tx,"db",&context,2,&blocked).unwrap();
        let kept:String=tx.query_row("SELECT diagnostic FROM recognition_learning_fit_review
            WHERE scope='db' AND context_key=?1",params![&context],|r|r.get(0)).unwrap();
        assert_eq!(serde_json::from_str::<Value>(&kept).unwrap(),result);
        revoke_pending(&tx,"db","type-a").unwrap();
        tx.rollback().unwrap();
        assert_eq!(pending_fit_reviews(&conn,"db").unwrap(),vec![(context,2)]);
        assert!(pending_fit_reviews(&conn,"other-db").unwrap().is_empty());
    }
    #[test]
    fn pending_delta_preserves_sealed_facts_and_rolls_back(){
        let mut conn=Connection::open_in_memory().unwrap();
        conn.execute_batch("PRAGMA foreign_keys=ON").unwrap();
        prepare(&conn).unwrap();
        let original=prepared("a",1,2);
        let mut new=prepared("a",1,3);
        let unchanged=prepared("a",2,1).facts.pop().unwrap();
        new.facts.push(unchanged.clone());
        let mut original=original;
        original.facts.push(unchanged.clone());
        original.facts.sort();new.facts.sort();
        let tx=conn.transaction().unwrap();
        apply(&tx,"db",&original).unwrap();tx.commit().unwrap();
        let tx=conn.transaction().unwrap();mark_pending(&tx,"db","a").unwrap();tx.commit().unwrap();
        let p=json!({"version":1,"roles":[1]});
        assert!(pattern_totals(&conn,"db",&p).is_err());
        let tx=conn.transaction().unwrap();
        assert_eq!(existing(&tx,"db","a").unwrap(),original.facts);
        assert!(verified_facts(&tx,"db","a",&original.digest).unwrap().is_none());
        apply(&tx,"db",&new).unwrap();tx.rollback().unwrap();
        let tx=conn.transaction().unwrap();
        assert_eq!(existing(&tx,"db","a").unwrap(),original.facts);
        // If an unchanged fact were deleted by replacement this trigger fails.
        tx.execute_batch("CREATE TRIGGER protect_unchanged BEFORE DELETE ON recognition_learning_facts
            WHEN OLD.context_key LIKE '%[2]%' BEGIN SELECT RAISE(ABORT,'unchanged fact deleted'); END;").unwrap();
        apply(&tx,"db",&new).unwrap();tx.commit().unwrap();
        assert_eq!(pattern_totals(&conn,"db",&p).unwrap()[0]["amount"],3);
        assert_eq!(pattern_totals(&conn,"db",&json!({"version":1,"roles":[2]})).unwrap()[0]["amount"],1);
    }
    #[test]
    fn pattern_ledger_replaces_and_retracts_only_the_affected_order(){
        let mut conn=Connection::open_in_memory().unwrap();
        conn.execute_batch("PRAGMA foreign_keys=ON").unwrap();
        prepare(&conn).unwrap();
        let a=prepared("a",1,2);let b=prepared("b",2,1);
        let p=json!({"version":1,"roles":[2]});
        let tx=conn.transaction().unwrap();apply(&tx,"db",&a).unwrap();apply(&tx,"db",&b).unwrap();tx.commit().unwrap();
        let baseline=pattern_totals(&conn,"db",&p).unwrap();
        assert_eq!(baseline.len(),1);assert_eq!(baseline[0]["amount"],1);
        let tx=conn.transaction().unwrap();
        apply(&tx,"db",&a).unwrap();apply(&tx,"db",&prepared("a",1,3)).unwrap();
        apply(&tx,"db",&prepared("a2",1,5)).unwrap();tx.commit().unwrap();
        assert_eq!(pattern_totals(&conn,"db",&p).unwrap(),baseline);
        let tx=conn.transaction().unwrap();mark_pending(&tx,"db","a").unwrap();
        revoke_pending(&tx,"db","a").unwrap();tx.commit().unwrap();
        assert_eq!(pattern_totals(&conn,"db",&p).unwrap(),baseline);
        let other=pattern_totals(&conn,"db",&json!({"version":1,"roles":[1]})).unwrap();
        assert_eq!(other[0]["amount"],5);
        assert!(pattern_totals(&conn,"another-db",&p).unwrap().is_empty());

        // A verified positive-only report uses the same fact schema
        // and exact delta/retraction path as all other contributions.
        let pattern=json!({"version":1,"roles":[1,8]});
        let key=json!({"pattern":pattern,"task":"product_ownership","feature":{"sourceKind":"product"},"client":null}).to_string();
        let report=json!({"featureVersion":FEATURE_VERSION,"uniqueOrders":1,
            "status":"diagnostic_only","eligibleForDurableLearning":false,
            "auditCoverage":{"verifiedManifestOrders":1},"statistics":[],"fieldStatistics":[],
            "fieldContextStatistics":[{"key":key,"counts":{
                "observationCount":1,"independentOrders":1,"weakIndependentOrders":0,
                "weakUnchangedCount":0,"explicitCorrectionCount":1,"explicitCorrectionOrders":1,
                "pendingCorrectionCount":0,"unresolvedCount":0,"weakCandidates":{},
                "explicitPositiveCandidates":{"previous":1},"explicitNegativeCandidates":{},
                "weakCandidateOrders":{},"explicitPositiveCandidateOrders":{"previous":1},
                "explicitNegativeCandidateOrders":{},"eligibleForAutomaticDecision":false}}]});
        let positive=Prepared{id:"unbound".into(),digest:"1".repeat(64),facts:facts(&report).unwrap()};
        let tx=conn.transaction().unwrap();apply(&tx,"db",&positive).unwrap();
        apply(&tx,"db",&positive).unwrap();tx.commit().unwrap();
        let totals=pattern_totals(&conn,"db",&pattern).unwrap();
        assert!(totals.iter().any(|v|v["metric"]=="explicitPositiveCandidates"&&v["candidate"]=="previous"&&v["amount"]==1));
        assert!(!totals.iter().any(|v|v["metric"]=="explicitNegativeCandidates"));
        let mut changed_report=report.clone();
        changed_report["fieldContextStatistics"][0]["counts"]["explicitPositiveCandidates"]=json!({"next":1});
        changed_report["fieldContextStatistics"][0]["counts"]["explicitPositiveCandidateOrders"]=json!({"next":1});
        let replacement=Prepared{id:positive.id.clone(),digest:"2".repeat(64),facts:facts(&changed_report).unwrap()};
        let tx=conn.transaction().unwrap();apply(&tx,"db",&replacement).unwrap();tx.commit().unwrap();
        let totals=pattern_totals(&conn,"db",&pattern).unwrap();
        assert!(totals.iter().any(|v|v["metric"]=="explicitPositiveCandidates"&&v["candidate"]=="next"&&v["amount"]==1));
        assert!(!totals.iter().any(|v|v["candidate"]=="previous"));
        let tx=conn.transaction().unwrap();mark_pending(&tx,"db","unbound").unwrap();
        revoke_pending(&tx,"db","unbound").unwrap();tx.commit().unwrap();
        assert!(pattern_totals(&conn,"db",&pattern).unwrap().is_empty());
        assert_eq!(pattern_totals(&conn,"db",&p).unwrap(),baseline);
    }
}
) ELSE '{}' END AS initial_analysis_json,
                '[]' AS before_rows_json,'[]' AS after_rows_json,
                '2026-01-01T00:00:00Z' AS recorded_at,NULL AS context_json FROM audit_fixture;").unwrap();
        let tx=conn.transaction().unwrap();
        let good=std::sync::Arc::new(json!(super::super::audit_events_for_order(&tx,"good").unwrap()));
        assert!(super::super::audit_events_for_order(&tx,"bad").unwrap_err().storage_failure());
        let bad=std::sync::Arc::new(json!([]));
        let mut updates=vec![
            ApprovalRevocation{key:"first".into(),current:true,encoded:"old".into(),
                audits:Some(vec![("good".into(),good.clone()),("bad".into(),bad.clone())])},
            ApprovalRevocation{key:"second".into(),current:true,encoded:"old".into(),
                audits:Some(vec![("good".into(),good)])},
        ];
        assert_eq!(verify_revocation_audits(&tx,&mut updates).unwrap(),0);
        assert_eq!(updates.len(),2);
        let mut required=vec![ApprovalRevocation{key:"required".into(),current:true,encoded:"old".into(),
            audits:Some(vec![("bad".into(),bad)])}];
        assert!(verify_revocation_audits(&tx,&mut required).is_err());
        tx.rollback().unwrap();
    }
    #[test]
    fn revocation_cas_miss_does_not_decode_unrelated_slot(){
        let mut conn=Connection::open_in_memory().unwrap();
        prepare(&conn).unwrap();
        let tx=conn.transaction().unwrap();
        prepare_approval(&tx).unwrap();
        tx.execute("INSERT INTO recognition_learning_approval(scope,feature_version,context_key,current,previous)
            VALUES('db',?1,'empty',NULL,X'01'),('db',?1,'changed','new',X'01'),('db',?1,'independent','old',NULL)",
            [FEATURE_VERSION]).unwrap();
        let updates=["empty","changed","independent"].into_iter().map(|key|
            ApprovalRevocation{key:key.into(),current:true,encoded:"old".into(),audits:None}).collect::<Vec<_>>();
        assert_eq!(apply_approval_revocations(&tx,"db",&updates).unwrap(),1);
        assert_eq!(approved_slots(&tx,"db","independent").unwrap(),None);
        let retained:String=tx.query_row("SELECT current FROM recognition_learning_approval WHERE context_key='changed'",
            [],|r|r.get(0)).unwrap();
        assert_eq!(retained,"new");
        tx.commit().unwrap();
    }
    #[test]
    fn positive_diagnostic_finish_checks_durable_reservation_before_mutation(){
        let mut conn=Connection::open_in_memory().unwrap();
        prepare(&conn).unwrap();
        let mut order=prepared("a",1,1);
        order.facts[0].2="weakCandidateOrders".into();
        let key=&order.facts[0].1;
        let tx=conn.transaction().unwrap();
        apply(&tx,"db",&order).unwrap();
        let a="a".repeat(64);let b="b".repeat(64);
        let holdout=BTreeSet::from([a.clone(),b.clone()]);
        assert!(reserve_fit_review(&tx,"db",key,1,"input",&holdout,true).unwrap());
        // This is a storage-boundary fixture, not an actual fit or approval.
        let result=json!({"automaticReviewInput":"input","probability":{"approved":false,
            "activeBlendWeight":0.0,"eligibleForAutomaticDecision":false,
            "approvalReview":{"frozenCandidate":{"context":serde_json::from_str::<Value>(key).unwrap(),
                "cohortOrderHashes":{"validation":holdout}}}}});
        let mut wrong=result.clone();
        wrong["probability"]["approvalReview"]["frozenCandidate"]["cohortOrderHashes"]["validation"]=json!([a]);
        assert!(finish_fit_review(&tx,"db",key,1,&wrong).is_err());
        assert!(finish_fit_review(&tx,"db",key,2,&result).is_err());
        tx.execute("UPDATE recognition_learning_fit_review SET reserved_holdout_digest=NULL WHERE context_key=?1",[key]).unwrap();
        assert!(finish_fit_review(&tx,"db",key,1,&result).is_err());
        tx.execute("UPDATE recognition_learning_fit_review SET reserved_holdout_digest=?2,used_holdout='[]' WHERE context_key=?1",
            params![key,holdout_digest(&holdout).unwrap()]).unwrap();
        assert!(finish_fit_review(&tx,"db",key,1,&result).is_err());
        let (completed,diagnostic):(i64,Option<String>)=tx.query_row(
            "SELECT completed,diagnostic FROM recognition_learning_fit_review WHERE context_key=?1",[key],
            |r|Ok((r.get(0)?,r.get(1)?))).unwrap();
        assert_eq!((completed,diagnostic),(0,None));
        tx.execute("UPDATE recognition_learning_fit_review SET used_holdout=?2 WHERE context_key=?1",
            params![key,serde_json::to_string(&holdout).unwrap()]).unwrap();
        finish_fit_review(&tx,"db",key,1,&result).unwrap();
        assert!(finish_fit_review(&tx,"db",key,1,&result).is_err());
        assert!(!approval_storage_exists(&tx).unwrap());
        tx.commit().unwrap();
    }
    #[test]
    fn legacy_reservation_migration_preserves_consumption_without_proving_retry(){
        let mut conn=Connection::open_in_memory().unwrap();
        conn.execute_batch("CREATE TABLE recognition_learning_fit_review(
            scope TEXT NOT NULL,feature_version INTEGER NOT NULL,context_key TEXT NOT NULL,
            generation INTEGER NOT NULL,completed INTEGER NOT NULL DEFAULT 0,
            last_input TEXT,reserved_input TEXT,used_holdout TEXT NOT NULL DEFAULT '[]',
            diagnostic TEXT,PRIMARY KEY(scope,feature_version,context_key));").unwrap();
        let used=BTreeSet::from(["old-order".to_owned()]);
        conn.execute("INSERT INTO recognition_learning_fit_review
            (scope,feature_version,context_key,generation,reserved_input,used_holdout)
            VALUES('db',?1,'context',1,'old-input',?2)",
            params![FEATURE_VERSION,serde_json::to_string(&used).unwrap()]).unwrap();
        prepare(&conn).unwrap();
        prepare(&conn).unwrap();
        let tx=conn.transaction().unwrap();
        assert!(!reserve_fit_review(&tx,"db","context",1,"old-input",&used,true).unwrap());
        assert!(!reserve_fit_review(&tx,"db","context",1,"new-input",&used,true).unwrap());
        let fresh=BTreeSet::from(["new-order".to_owned()]);
        assert!(reserve_fit_review(&tx,"db","context",1,"new-input",&fresh,true).unwrap());
        let stored:String=tx.query_row("SELECT used_holdout FROM recognition_learning_fit_review
            WHERE scope='db' AND context_key='context'",[],|r|r.get(0)).unwrap();
        assert_eq!(serde_json::from_str::<BTreeSet<String>>(&stored).unwrap(),
            BTreeSet::from(["old-order".to_owned(),"new-order".to_owned()]));
        tx.commit().unwrap();
    }
    #[test]
    fn approval_reference_errors_do_not_block_independent_workflow_retraction(){
        let mut conn=Connection::open_in_memory().unwrap();
        prepare(&conn).unwrap();
        let tx=conn.transaction().unwrap();
        let empty=approval_references(&tx,"db",None).unwrap();
        let (updates,held)=prepare_approval_revocations(&tx,&json!({}),&empty,&BTreeMap::new()).unwrap();
        assert!(updates.is_empty()&&held==0);
        // Isolated storage/retraction fixture only; no native approval or
        // operational authority is created by these synthetic rows.
        prepare_approval(&tx).unwrap();
        let record=json!({"businessRevision":1,"contributionVersion":CONTRIBUTION_VERSION,
            "evidence":{"a":{"workflowBoundary":{}}}}).to_string();
        tx.execute("INSERT INTO recognition_learning_approval(scope,feature_version,context_key,current,previous)
            VALUES(?1,?2,'mixed','{broken',?3)",params!["db",FEATURE_VERSION,record]).unwrap();
        tx.execute("INSERT INTO recognition_learning_approval(scope,feature_version,context_key,current)
            VALUES(?1,?2,'unknown','{}')",params!["db",FEATURE_VERSION]).unwrap();
        tx.execute("INSERT INTO recognition_learning_approval(scope,feature_version,context_key,current)
            VALUES(?1,?2,X'01',?3)",params!["db",FEATURE_VERSION,record]).unwrap();
        let selected=approval_references(&tx,"db",Some(&["a".to_owned()])).unwrap();
        assert_eq!(selected.held,3);
        assert_eq!(selected.orders,BTreeSet::from(["a".to_owned()]));
        assert!(prepare_approval_revocations(&tx,&json!({}),&selected,&BTreeMap::new()).is_err());
        let state=json!({"revision":2,"orders":[{"id":"a","deletedAt":"2026-01-01T00:00:00Z"}],
            "workflow":{"shipments":[],"groups":[],"events":[]}});
        let (mut updates,held)=prepare_approval_revocations(&tx,&state,&selected,&BTreeMap::new()).unwrap();
        assert_eq!(held,3);
        assert_eq!(updates.len(),1);
        assert_eq!(verify_revocation_audits(&tx,&mut updates).unwrap(),0);
        assert_eq!(apply_approval_revocations(&tx,"db",&updates).unwrap(),0);
        assert_eq!(approved_slots(&tx,"db","mixed").unwrap(),Some([Some("{broken".into()),None]));
        assert_eq!(approved_slots(&tx,"db","unknown").unwrap(),Some([Some("{}".into()),None]));
        tx.rollback().unwrap();
    }
    #[test]
    fn unchanged_or_replacement_rejects_corrupt_affected_aggregate(){
        let mut conn=Connection::open_in_memory().unwrap();
        prepare(&conn).unwrap();
        prepare(&conn).unwrap();
        let a=prepared("a",1,2);let b=prepared("b",1,3);let other=prepared("c",2,4);
        let tx=conn.transaction().unwrap();
        for p in [&a,&b,&other]{apply(&tx,"db",p).unwrap();}
        assert!(!approval_storage_exists(&tx).unwrap());
        tx.commit().unwrap();
        prepare(&conn).unwrap();
        // The stored sum exceeds either contributor: the old >= check
        // would accept it, including the identical-contribution path.
        conn.execute("UPDATE recognition_learning_totals SET amount=6
            WHERE context_key=?1",params![&a.facts[0].1]).unwrap();
        let tx=conn.transaction().unwrap();
        assert!(apply(&tx,"db",&a).is_err());
        assert!(apply(&tx,"db",&prepared("a",1,7)).is_err());
        assert_eq!(existing(&tx,"db","a").unwrap(),a.facts);
        tx.rollback().unwrap();
        assert!(pattern_totals(&conn,"db",&json!({"version":1,"roles":[1]})).is_err());
        assert_eq!(pattern_totals(&conn,"db",&json!({"version":1,"roles":[2]})).unwrap()[0]["amount"],4);
        conn.execute("DELETE FROM recognition_learning_totals WHERE context_key=?1",
            params![&a.facts[0].1]).unwrap();
        let tx=conn.transaction().unwrap();
        assert!(apply(&tx,"db",&a).is_err());
        tx.rollback().unwrap();
    }
    #[test]
    fn pattern_read_rejects_mixed_contribution_versions_without_global_veto(){
        let mut conn=Connection::open_in_memory().unwrap();
        prepare(&conn).unwrap();
        let a=prepared("a",1,2);let b=prepared("b",1,3);let c=prepared("c",2,4);
        let tx=conn.transaction().unwrap();
        for p in [&a,&b,&c]{apply(&tx,"db",p).unwrap();}
        tx.commit().unwrap();
        conn.execute("UPDATE recognition_learning_fingerprints SET contribution_version=?1 WHERE order_id='b'",
            params![CONTRIBUTION_VERSION-1]).unwrap();
        assert!(pattern_totals(&conn,"db",&json!({"version":1,"roles":[1]})).is_err());
        assert_eq!(pattern_totals(&conn,"db",&json!({"version":1,"roles":[2]})).unwrap()[0]["amount"],4);
        let tx=conn.transaction().unwrap();
        apply(&tx,"db",&b).unwrap();tx.commit().unwrap();
        assert_eq!(pattern_totals(&conn,"db",&json!({"version":1,"roles":[1]})).unwrap()[0]["amount"],5);
    }
    #[test]
    fn verified_candidate_orders_only_return_the_requested_context(){
        let mut conn=Connection::open_in_memory().unwrap();
        prepare(&conn).unwrap();
        let key=json!({"pattern":{"version":1,"roles":[1]},"task":"recipient_ownership",
            "feature":{"sourceKind":"address"},"client":null});
        let mut other=key.clone();other["client"]=json!("other");
        let mut order=prepared("a",1,2);
        order.facts=vec![
            ("fieldContextStatistics".into(),key.to_string(),"weakCandidateOrders".into(),"previous".into(),1),
            ("fieldContextStatistics".into(),other.to_string(),"weakCandidateOrders".into(),"next".into(),1),
        ];
        order.facts.sort();
        let tx=conn.transaction().unwrap();
        apply(&tx,"db",&order).unwrap();tx.commit().unwrap();
        let tx=conn.transaction().unwrap();
        let facts=verified_facts(&tx,"db","a",&order.digest).unwrap().unwrap();
        let counts=facts.candidate_orders(&key).unwrap().unwrap();
        assert_eq!(counts["weakCandidateOrders"],json!({"previous":1}));
        assert!(verified_facts(&tx,"other-db","a",&order.digest).unwrap().is_none());
        assert!(verified_facts(&tx,"db","a","changed").unwrap().is_none());
        mark_pending(&tx,"db","a").unwrap();
        assert!(verified_facts(&tx,"db","a",&order.digest).unwrap().is_none());
        tx.rollback().unwrap();
        // Exercise the existing writer and durable review transaction.
        let mut type_order=prepared("type-a",1,1);
        type_order.facts[0].2="weakCandidateOrders".into();
        let context=type_order.facts[0].1.clone();
        let tx=conn.transaction().unwrap();
        apply(&tx,"db",&type_order).unwrap();tx.commit().unwrap();
        assert_eq!(pending_fit_reviews(&conn,"db").unwrap(),vec![(context.clone(),1)]);
        let tx=conn.transaction().unwrap();
        apply(&tx,"db",&type_order).unwrap();tx.commit().unwrap();
        assert_eq!(pending_fit_reviews(&conn,"db").unwrap(),vec![(context.clone(),1)]);
        let holdout=BTreeSet::from(["held".to_owned()]);
        let tx=conn.transaction().unwrap();
        assert!(reserve_fit_review(&tx,"db",&context,1,"first",&holdout,false).unwrap());
        let preflight:(Option<String>,String)=tx.query_row("SELECT reserved_input,used_holdout FROM recognition_learning_fit_review
            WHERE scope='db' AND context_key=?1",params![&context],|r|Ok((r.get(0)?,r.get(1)?))).unwrap();
        assert!(preflight.0.is_none());
        assert_eq!(preflight.1,"[]");
        assert!(reserve_fit_review(&tx,"db",&context,1,"first",&holdout,true).unwrap());
        tx.commit().unwrap();
        let tx=conn.transaction().unwrap();
        assert!(!reserve_fit_review(&tx,"db",&context,1,"different",&holdout,true).unwrap());
        assert!(reserve_fit_review(&tx,"db",&context,1,"first",&holdout,true).unwrap());
        assert!(reserve_fit_review(&tx,"db",&context,1,"first",&BTreeSet::new(),false).unwrap());
        let changed=BTreeSet::from(["held".to_owned(),"new".to_owned()]);
        assert!(!reserve_fit_review(&tx,"db",&context,1,"first",&changed,false).unwrap());
        assert!(!reserve_fit_review(&tx,"db",&context,1,"first",&changed,true).unwrap());
        assert!(!reserve_fit_review(&tx,"db",&context,1,"first",&BTreeSet::new(),true).unwrap());
        tx.execute("UPDATE recognition_learning_fit_review SET reserved_holdout_digest=NULL WHERE scope='db' AND context_key=?1",[&context]).unwrap();
        assert!(!reserve_fit_review(&tx,"db",&context,1,"first",&holdout,true).unwrap());
        assert!(!reserve_fit_review(&tx,"db",&context,1,"first",&BTreeSet::new(),false).unwrap());
        let used:String=tx.query_row("SELECT used_holdout FROM recognition_learning_fit_review WHERE scope='db' AND context_key=?1",[&context],|r|r.get(0)).unwrap();
        assert_eq!(serde_json::from_str::<BTreeSet<String>>(&used).unwrap(),holdout);
        let result=json!({"automaticReviewInput":"first","probability":{"approved":false,
            "activeBlendWeight":0.0,"eligibleForAutomaticDecision":false}});
        finish_fit_review(&tx,"db",&context,1,&result).unwrap();
        tx.commit().unwrap();
        assert!(pending_fit_reviews(&conn,"db").unwrap().is_empty());
        let tx=conn.transaction().unwrap();
        type_order.digest="a".repeat(64);
        apply(&tx,"db",&type_order).unwrap();tx.commit().unwrap();
        assert_eq!(pending_fit_reviews(&conn,"db").unwrap(),vec![(context.clone(),2)]);
        let tx=conn.transaction().unwrap();
        assert!(!reserve_fit_review(&tx,"db",&context,2,"first",&holdout,false).unwrap());
        assert!(!reserve_fit_review(&tx,"db",&context,2,"different",&holdout,false).unwrap());
        assert!(!reserve_fit_review(&tx,"db",&context,2,"first",&holdout,true).unwrap());
        assert!(!reserve_fit_review(&tx,"db",&context,2,"different",&holdout,true).unwrap());
        let blocked=json!({"probability":{"approved":false,"activeBlendWeight":0.0,
            "eligibleForAutomaticDecision":false}});
        finish_fit_review(&tx,"db",&context,2,&blocked).unwrap();
        let kept:String=tx.query_row("SELECT diagnostic FROM recognition_learning_fit_review
            WHERE scope='db' AND context_key=?1",params![&context],|r|r.get(0)).unwrap();
        assert_eq!(serde_json::from_str::<Value>(&kept).unwrap(),result);
        revoke_pending(&tx,"db","type-a").unwrap();
        tx.rollback().unwrap();
        assert_eq!(pending_fit_reviews(&conn,"db").unwrap(),vec![(context,2)]);
        assert!(pending_fit_reviews(&conn,"other-db").unwrap().is_empty());
    }
    #[test]
    fn pending_delta_preserves_sealed_facts_and_rolls_back(){
        let mut conn=Connection::open_in_memory().unwrap();
        conn.execute_batch("PRAGMA foreign_keys=ON").unwrap();
        prepare(&conn).unwrap();
        let original=prepared("a",1,2);
        let mut new=prepared("a",1,3);
        let unchanged=prepared("a",2,1).facts.pop().unwrap();
        new.facts.push(unchanged.clone());
        let mut original=original;
        original.facts.push(unchanged.clone());
        original.facts.sort();new.facts.sort();
        let tx=conn.transaction().unwrap();
        apply(&tx,"db",&original).unwrap();tx.commit().unwrap();
        let tx=conn.transaction().unwrap();mark_pending(&tx,"db","a").unwrap();tx.commit().unwrap();
        let p=json!({"version":1,"roles":[1]});
        assert!(pattern_totals(&conn,"db",&p).is_err());
        let tx=conn.transaction().unwrap();
        assert_eq!(existing(&tx,"db","a").unwrap(),original.facts);
        assert!(verified_facts(&tx,"db","a",&original.digest).unwrap().is_none());
        apply(&tx,"db",&new).unwrap();tx.rollback().unwrap();
        let tx=conn.transaction().unwrap();
        assert_eq!(existing(&tx,"db","a").unwrap(),original.facts);
        // If an unchanged fact were deleted by replacement this trigger fails.
        tx.execute_batch("CREATE TRIGGER protect_unchanged BEFORE DELETE ON recognition_learning_facts
            WHEN OLD.context_key LIKE '%[2]%' BEGIN SELECT RAISE(ABORT,'unchanged fact deleted'); END;").unwrap();
        apply(&tx,"db",&new).unwrap();tx.commit().unwrap();
        assert_eq!(pattern_totals(&conn,"db",&p).unwrap()[0]["amount"],3);
        assert_eq!(pattern_totals(&conn,"db",&json!({"version":1,"roles":[2]})).unwrap()[0]["amount"],1);
    }
    #[test]
    fn pattern_ledger_replaces_and_retracts_only_the_affected_order(){
        let mut conn=Connection::open_in_memory().unwrap();
        conn.execute_batch("PRAGMA foreign_keys=ON").unwrap();
        prepare(&conn).unwrap();
        let a=prepared("a",1,2);let b=prepared("b",2,1);
        let p=json!({"version":1,"roles":[2]});
        let tx=conn.transaction().unwrap();apply(&tx,"db",&a).unwrap();apply(&tx,"db",&b).unwrap();tx.commit().unwrap();
        let baseline=pattern_totals(&conn,"db",&p).unwrap();
        assert_eq!(baseline.len(),1);assert_eq!(baseline[0]["amount"],1);
        let tx=conn.transaction().unwrap();
        apply(&tx,"db",&a).unwrap();apply(&tx,"db",&prepared("a",1,3)).unwrap();
        apply(&tx,"db",&prepared("a2",1,5)).unwrap();tx.commit().unwrap();
        assert_eq!(pattern_totals(&conn,"db",&p).unwrap(),baseline);
        let tx=conn.transaction().unwrap();mark_pending(&tx,"db","a").unwrap();
        revoke_pending(&tx,"db","a").unwrap();tx.commit().unwrap();
        assert_eq!(pattern_totals(&conn,"db",&p).unwrap(),baseline);
        let other=pattern_totals(&conn,"db",&json!({"version":1,"roles":[1]})).unwrap();
        assert_eq!(other[0]["amount"],5);
        assert!(pattern_totals(&conn,"another-db",&p).unwrap().is_empty());

        // A verified positive-only report uses the same fact schema
        // and exact delta/retraction path as all other contributions.
        let pattern=json!({"version":1,"roles":[1,8]});
        let key=json!({"pattern":pattern,"task":"product_ownership","feature":{"sourceKind":"product"},"client":null}).to_string();
        let report=json!({"featureVersion":FEATURE_VERSION,"uniqueOrders":1,
            "status":"diagnostic_only","eligibleForDurableLearning":false,
            "auditCoverage":{"verifiedManifestOrders":1},"statistics":[],"fieldStatistics":[],
            "fieldContextStatistics":[{"key":key,"counts":{
                "observationCount":1,"independentOrders":1,"weakIndependentOrders":0,
                "weakUnchangedCount":0,"explicitCorrectionCount":1,"explicitCorrectionOrders":1,
                "pendingCorrectionCount":0,"unresolvedCount":0,"weakCandidates":{},
                "explicitPositiveCandidates":{"previous":1},"explicitNegativeCandidates":{},
                "weakCandidateOrders":{},"explicitPositiveCandidateOrders":{"previous":1},
                "explicitNegativeCandidateOrders":{},"eligibleForAutomaticDecision":false}}]});
        let positive=Prepared{id:"unbound".into(),digest:"1".repeat(64),facts:facts(&report).unwrap()};
        let tx=conn.transaction().unwrap();apply(&tx,"db",&positive).unwrap();
        apply(&tx,"db",&positive).unwrap();tx.commit().unwrap();
        let totals=pattern_totals(&conn,"db",&pattern).unwrap();
        assert!(totals.iter().any(|v|v["metric"]=="explicitPositiveCandidates"&&v["candidate"]=="previous"&&v["amount"]==1));
        assert!(!totals.iter().any(|v|v["metric"]=="explicitNegativeCandidates"));
        let mut changed_report=report.clone();
        changed_report["fieldContextStatistics"][0]["counts"]["explicitPositiveCandidates"]=json!({"next":1});
        changed_report["fieldContextStatistics"][0]["counts"]["explicitPositiveCandidateOrders"]=json!({"next":1});
        let replacement=Prepared{id:positive.id.clone(),digest:"2".repeat(64),facts:facts(&changed_report).unwrap()};
        let tx=conn.transaction().unwrap();apply(&tx,"db",&replacement).unwrap();tx.commit().unwrap();
        let totals=pattern_totals(&conn,"db",&pattern).unwrap();
        assert!(totals.iter().any(|v|v["metric"]=="explicitPositiveCandidates"&&v["candidate"]=="next"&&v["amount"]==1));
        assert!(!totals.iter().any(|v|v["candidate"]=="previous"));
        let tx=conn.transaction().unwrap();mark_pending(&tx,"db","unbound").unwrap();
        revoke_pending(&tx,"db","unbound").unwrap();tx.commit().unwrap();
        assert!(pattern_totals(&conn,"db",&pattern).unwrap().is_empty());
        assert_eq!(pattern_totals(&conn,"db",&p).unwrap(),baseline);
    }
}
