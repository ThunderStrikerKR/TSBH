//! Diagnostic profile fitting, not an independent classifier or approval route.
//! One pattern per request; truth from verified confirmation observations.
//! All trials reuse the native common graph. Caller-supplied catalog and
//! timestamps cannot certify historical provenance.
use serde_json::{json,Value};
use std::collections::{BTreeMap,BTreeSet};
use super::{observations,weights,learning_context,learning_evaluation as probability};
use sha2::{Digest,Sha256};

// The revision and confirmed-title counts are bookkeeping/client-selection
// inputs, not AnalyzeOrder inputs. All other supplied state fields are
// included, even if the current evaluator ignores some. Match exact content
// rather than treating a different catalog at the same revision as history.
pub(super) fn catalog_input_digest(state:&Value)->Result<String,String>{
    struct HashWriter(Sha256);
    impl std::io::Write for HashWriter{
        fn write(&mut self,b:&[u8])->std::io::Result<usize>{self.0.update(b);Ok(b.len())}
        fn flush(&mut self)->std::io::Result<()>{Ok(())}
    }
    let object=state.as_object().ok_or("분석 입력 객체 누락")?;
    if !state["products"].is_array()||!state["aliases"].is_array(){
        return Err("분석 상품 입력 누락".into());
    }
    let mut writer=HashWriter(Sha256::new());
    writer.0.update(b"bando-recognition-catalog-input-v1\0");
    let mut keys=object.keys().filter(|key|!matches!(key.as_str(),"revision"|"confirmedTitleCounts"))
        .collect::<Vec<_>>();
    keys.sort_unstable();
    for key in keys{
        serde_json::to_writer(&mut writer,&(key,&object[key])).map_err(|_|"분석 입력 지문 생성 실패")?;
        writer.0.update(b"\0");
    }
    Ok(format!("{:x}",writer.0.finalize()))
}
#[derive(Clone,Default)]
struct Tally{strong_ok:u64,strong_n:u64,weak_ok:u64,weak_n:u64,
    strong_macro:f64,weak_macro:f64,strong_orders:u64,weak_orders:u64}
impl Tally{
    fn add(&mut self,local:&Self){
        self.strong_ok+=local.strong_ok;self.strong_n+=local.strong_n;
        self.weak_ok+=local.weak_ok;self.weak_n+=local.weak_n;
        if local.strong_n>0{self.strong_orders+=1;self.strong_macro+=local.strong_ok as f64/local.strong_n as f64;}
        if local.weak_n>0{self.weak_orders+=1;self.weak_macro+=local.weak_ok as f64/local.weak_n as f64;}
    }
    fn wire(&self)->Value{
        json!({"corrected":{"correct":self.strong_ok,"total":self.strong_n,"orders":self.strong_orders,
            "orderMacro":(self.strong_orders>0).then(||self.strong_macro/self.strong_orders as f64)},
            "unchangedProxy":{"correct":self.weak_ok,"total":self.weak_n,"orders":self.weak_orders,
            "orderMacro":(self.weak_orders>0).then(||self.weak_macro/self.weak_orders as f64)}})
    }
}
fn choose(scores:&[Tally])->usize{
    let Some(base)=scores.first()else{return 0;};
    if base.strong_orders==0||base.weak_orders==0{return 0;}
    let mut best=0;
    for (i,s) in scores.iter().enumerate().skip(1){
        if s.strong_n!=base.strong_n||s.weak_n!=base.weak_n||
            s.strong_orders!=base.strong_orders||s.weak_orders!=base.weak_orders{continue;}
        if s.weak_macro+1e-10<base.weak_macro||s.weak_ok<base.weak_ok{continue;}
        if s.strong_macro>scores[best].strong_macro+1e-10&&s.strong_ok>=base.strong_ok{best=i;}
    }
    best
}
fn date(v:&Value)->Option<chrono::DateTime<chrono::FixedOffset>>{
    chrono::DateTime::parse_from_rfc3339(v.as_str()?).ok()
}
// Shared catalog payloads are validated once per request, not copied or
// rehashed for every order. Inline legacy diagnostics remain compatible.
type FrozenCatalogs<'a>=BTreeMap<&'a str,&'a Value>;
fn frozen_catalogs(payload:&Value)->Result<FrozenCatalogs<'_>,String>{
    let mut catalogs=FrozenCatalogs::new();
    if let Some(values)=payload.get("frozenCatalogs"){
        for (digest,state) in values.as_object().ok_or("동결 입력 목록 오류")?{
            if catalog_input_digest(state)?!=*digest{return Err("동결 입력 지문 불일치".into());}
            catalogs.insert(digest.as_str(),state);
        }
    }
    Ok(catalogs)
}
fn frozen_input<'a>(entry:&'a Value,pattern:&Value,catalogs:&FrozenCatalogs<'a>)
    ->Result<(&'a str,&'a Value,Option<Value>),String>{
    let source=&entry["sourceOrder"];
    if source["learningActive"]!=true||source["deletedAt"].as_str().is_some_and(|v|!v.is_empty()){
        return Err("비활성 주문".into());
    }
    let snapshot=&source["confirmationSnapshot"];
    let first=&snapshot["recognitionBaseline"]["initialAnalysis"];
    if first["documentStructure"]["pattern"]!=*pattern{return Err("다른 패턴의 자료".into());}
    let raw=snapshot["raw"].as_str().filter(|s|!s.trim().is_empty()).ok_or("원문 누락")?;
    let context=&first["recognitionContext"];
    let inline=entry.get("frozenState");
    let state=match inline{
        Some(state)=>state,
        None=>*catalogs.get(context["catalogInputDigest"].as_str().ok_or("동결 입력 지문 누락")?)
            .ok_or("동결 입력을 찾을 수 없습니다.")?,
    };
    let revision=&context["catalogRevision"];
    if revision.is_null(){return Err("최초 카탈로그 개정 누락".into());}
    if let Some(expected)=context.get("catalogInputDigest"){
        let expected=expected.as_str().filter(|v|v.len()==64)
            .ok_or("최초 분석 입력 지문 오류")?;
        if inline.is_some()&&catalog_input_digest(state)?!=expected{
            return Err("최초 분석 입력 내용 불일치".into());
        }
    }else if revision!=&state["revision"]{
        return Err("동일 카탈로그 개정 확인 불가".into());
    }
    // A recorded first-analysis time is immutable evidence, not a caller choice.
    // Legacy diagnostic fixtures without a timestamp remain unverified.
    if let Some(recorded)=first["recognitionContext"].get("analysisAt"){
        let at=date(recorded).ok_or("최초 분석 시각 오류")?;
        if date(&entry["analysisAt"]).as_ref()!=Some(&at){return Err("최초 분석 시각 불일치".into());}
    }
    let client=first["recognitionContext"]["clientId"].as_str().map(|id|
        json!({"id":id,"orderType":first["recognitionContext"]["orderType"]}));
    // Historical edits lack a timestamped frozen reconstruction. Existing
    // learning ledger remains intact; do not use later knowledge for fit.
    if source["postConfirmationEdits"].as_array().is_some_and(|v|!v.is_empty())
        ||source.get("currentRecipients").is_some(){return Err("확정 후 정정 시점 재현 불가".into());}
    Ok((raw,state,client))
}
fn verified_comparison(source:&Value)->Result<Value,String>{
    let compared=observations::compare(source)?;
    if compared["status"]!="compared"||compared["auditCoverage"]!="verified_manifest"{
        return Err("검증된 정정 이력 누락".into());
    }
    Ok(compared)
}
fn collect_order(entry:&Value,pattern:&Value,profiles:&[weights::Profile],ctx:Option<&RelationContext<'_>>,
    catalogs:&FrozenCatalogs<'_>)->Result<Vec<Tally>,String>{
    let (raw,state,client)=frozen_input(entry,pattern,catalogs)?;
    let state=super::reception_state(state)?;
    let compared=verified_comparison(&entry["sourceOrder"])?;
    if let Some(ctx)=ctx{
        if ctx.client.is_some()&&learning_context::client_context(&entry["sourceOrder"],&compared).as_deref()!=ctx.client{
            return Err("검증된 거래처 문맥 불일치".into());
        }
    }
    let labels=compared["observations"].as_array().ok_or("검증 관측 누락")?.iter()
        .filter(|o|o["eligibleForCandidateLearning"]==true&&
            matches!(o["outcome"].as_str(),Some("explicit_correction_observed"|"unchanged_observed"))&&
            ctx.is_none_or(|ctx|ctx.matches(o)))
        .collect::<Vec<_>>();
    if labels.is_empty(){return Err("검증 관측 없음".into());}
    let mut scores=vec![Tally::default();profiles.len()];
    let mut pattern_matches=true;
    super::replay_common_profiles(raw,&state,client.as_ref(),profiles,|i,out|{
        if out["documentStructure"]["pattern"]!=*pattern{pattern_matches=false;return;}
        for o in &labels{
            let agree=u64::from(observations::replay_agreement(raw,out,o));
            if o["outcome"]=="explicit_correction_observed"{
                scores[i].strong_n+=1;scores[i].strong_ok+=agree;
            }else{scores[i].weak_n+=1;scores[i].weak_ok+=agree;}
        }
    })?;
    if !pattern_matches{return Err("고정 패턴 재현 불가".into());}
    Ok(scores)
}
pub(super) fn fit(payload:&Value)->Result<Value,String>{
    Ok(fit_feature(payload,true)?.0)
}
fn fit_feature(payload:&Value,include_holdout:bool)->Result<(Value,weights::Profile),String>{
    let catalogs=frozen_catalogs(payload)?;
    let pattern=&payload["pattern"];
    if !matches!(pattern["version"].as_u64(),Some(1|2|3))||
        !pattern["roles"].as_array().is_some_and(|a|!a.is_empty()&&a.len()<=4096&&
            a.iter().all(|v|v.as_u64().is_some_and(|x|(1..=31).contains(&x)))){
        return Err("단일 학습 패턴 필요".into());
    }
    let cutoff=date(&payload["validationFrom"]).ok_or("검증 시작 시각 누락")?;
    let as_of=date(&payload["evaluationAsOf"]).ok_or("검증 종료 시각 누락")?;
    if cutoff>=as_of{return Err("학습·검증 시각 순서 오류".into());}
    // The existing feature trial API can use the same three cohorts
    // and exact relation context as probability fitting. The old
    // two-cohort API remains compatible when calibrationFrom is absent.
    let calibration=if payload.get("calibrationFrom").is_some(){
        let from=date(&payload["calibrationFrom"]).ok_or("보정 시작 시각 누락")?;
        if from>=cutoff{return Err("학습·보정·검증 시각 순서 오류".into());}
        Some(from)
    }else{None};
    let ctx=if calibration.is_some(){Some(relation_context(payload,pattern)?)}else{None};
    let orders=payload["orders"].as_array().ok_or("확정 주문 목록 누락")?;
    let profiles=weights::training_trials();
    let mut ids=BTreeSet::new();
    let mut train=vec![Tally::default();profiles.len()];
    let mut test=Vec::new();
    let mut excluded=0usize;
    let mut reserved_calibration=0usize;
    for e in orders{
        let o=&e["sourceOrder"];
        let id=o["id"].as_str().filter(|v|!v.is_empty()).ok_or("주문 ID 누락")?;
        if !ids.insert(id){return Err("중복 주문".into());}
        if o["confirmationSnapshot"]["recognitionBaseline"]["initialAnalysis"]["documentStructure"]["pattern"]!=*pattern{
            return Err("서로 다른 패턴을 함께 학습할 수 없습니다.".into());
        }
        let (Some(start),Some(end))=(date(&e["analysisAt"]),date(&o["confirmedAt"]))else{excluded+=1;continue;};
        if let Some(from)=calibration.as_ref(){
            let Some(part)=cohort(&start,&end,from,&cutoff,&as_of)else{excluded+=1;continue;};
            if !probability_input_eligible(e,pattern,&start,&end,&catalogs){excluded+=1;continue;}
            match part{
                Cohort::Calibration=>{reserved_calibration+=1;continue;},
                Cohort::Validation=>{test.push(e);continue;},
                Cohort::Training=>{},
            }
        }else{
            if start>=end||end>=as_of{excluded+=1;continue;}
            if start>=cutoff{test.push(e);continue;}
            if end>=cutoff{excluded+=1;continue;}
        }
        match collect_order(e,pattern,&profiles,ctx.as_ref(),&catalogs){
            Ok(local)=>for (t,l) in train.iter_mut().zip(&local){t.add(l);},
            Err(_)=>excluded+=1,
        }
    }
    let selected=choose(&train);
    let pair=[profiles[0],profiles[selected]];
    let mut validation=[Tally::default(),Tally::default()];
    for e in test.into_iter().filter(|_|include_holdout){
        match collect_order(e,pattern,&pair,ctx.as_ref(),&catalogs){
            Ok(local)=>for (t,l) in validation.iter_mut().zip(&local){t.add(l);},
            Err(_)=>excluded+=1,
        }
    }
    Ok((json!({"status":"diagnostic_only","pattern":pattern,
        "trialCount":profiles.len(),"search":"finite_single_and_joint_feature_trials_v1",
        "globalOptimumClaimed":false,"chosenParameters":weights::parameters(profiles[selected]),
        "baselineParameters":weights::parameters(profiles[0]),
        "changedParameters":selected!=0,"training":{"baseline":train[0].wire(),"candidate":train[selected].wire()},
        "holdout":include_holdout.then(||json!({"baseline":validation[0].wire(),"candidate":validation[1].wire()})),
        "validationSharedWithProbability":!include_holdout,
        "excludedOrders":excluded,"reservedCalibrationOrders":reserved_calibration,
        "relationContext":ctx.as_ref().map(|c|json!({"task":c.task,"sourceKind":c.kind,"clientId":c.client})),
        "historicalProvenanceVerified":false,
        "approved":false,"decisionChanged":false,"eligibleForAutomaticDecision":false}),profiles[selected]))
}
pub(super) fn fit_both(payload:&Value)->Result<Value,String>{
    let (feature,chosen)=fit_feature(payload,false)?;
    Ok(json!({"feature":feature,"probability":fit_probability_replay(payload,Some(chosen))?}))
}
// F01: a single exact pattern and three disjoint chronological cohorts.
// Both analysis and confirmation must belong to the same interval.
type Date=chrono::DateTime<chrono::FixedOffset>;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum Cohort{Training,Calibration,Validation}
fn cohort(start:&Date,end:&Date,calibration:&Date,validation:&Date,as_of:&Date)->Option<Cohort>{
    if start>=end||end>=as_of{return None;}
    if end<calibration{return Some(Cohort::Training);}
    if start>=calibration&&end<validation{return Some(Cohort::Calibration);}
    if start>=validation{return Some(Cohort::Validation);}
    None
}
struct RelationContext<'a>{
    pattern:&'a Value,
    task:&'a str,
    kind:&'a str,
    client:Option<&'a str>,
}
fn relation_context<'a>(payload:&'a Value,pattern:&'a Value)->Result<RelationContext<'a>,String>{
    let task=payload["task"].as_str().ok_or("관계 학습 유형 누락")?;
    let kind=payload["sourceKind"].as_str().ok_or("원문 유형 누락")?;
    if !matches!((task,kind),("recipient_ownership","address"|"phone"|"mobile")|
        ("product_ownership","product")|("quantity_link","quantity")){
        return Err("현재 확률 검증이 지원하는 관계 문맥이 아닙니다.".into());
    }
    let client=if payload["clientId"].is_null(){None}else{
        Some(payload["clientId"].as_str().filter(|s|!s.is_empty()).ok_or("거래처 문맥 오류")?)
    };
    Ok(RelationContext{pattern,task,kind,client})
}
impl RelationContext<'_>{
    fn matches(&self,o:&Value)->bool{
        o["task"]==self.task&&o["sourceKind"]==self.kind&&
            o["eligibleForCandidateLearning"]==true&&
            matches!(o["outcome"].as_str(),Some("explicit_correction_observed"|"unchanged_observed"))&&
            (self.client.is_none()||o["outcome"]!="explicit_correction_observed"||
                o["auditClientId"].as_str()==self.client&&o["auditClientSelection"]=="MANUAL")
    }
}
#[derive(Default)]
struct Support{weak:u64,positive:u64,negative:u64}
type Supports=BTreeMap<String,Support>;

// Use the existing per-order contribution, not a new observation
// classifier, and never pool different patterns or client contexts.
fn add_training(order:&Value,ctx:&RelationContext<'_>,out:&mut Supports)->Result<bool,String>{
    let report=learning_context::summarize_confirmation(order)?;
    if report["auditCoverage"]["verifiedManifestOrders"]!=1{return Ok(false);}
    let key=json!({"pattern":ctx.pattern,"task":ctx.task,
        "feature":{"sourceKind":ctx.kind},"client":ctx.client});
    let Some(row)=report["fieldContextStatistics"].as_array().into_iter().flatten().find(|row|
        row["key"].as_str().and_then(|s|serde_json::from_str::<Value>(s).ok()).as_ref()==Some(&key))
        else{return Ok(false);};
    let counts=&row["counts"];
    let mut present=false;
    for (metric,which) in [("weakCandidateOrders",0),("explicitPositiveCandidateOrders",1),
        ("explicitNegativeCandidateOrders",2)]{
        let map=counts[metric].as_object().ok_or("학습 후보별 주문 수 누락")?;
        // Each input is one unique confirmed order.
        if map.values().any(|v|v.as_u64()!=Some(1)){return Err("독립 주문 기여량 규격 오류".into());}
        for name in map.keys(){
            let fact=out.entry(name.clone()).or_default();
            match which{0=>fact.weak+=1,1=>fact.positive+=1,_=>fact.negative+=1}
            present=true;
        }
    }
    Ok(present)
}

struct ProbabilitySample{
    base:Vec<f64>,
    labels:Vec<String>,
    truth:usize,
    strong:bool,
    baseline_confirmed:bool,
    blended_confirmed:Option<bool>,
    feature_confirmed:Option<bool>,
}
fn byte_span(raw:&str,geometry:&super::SourceGeometry<'_>,v:&Value)->Option<observations::Span>{
    let a=usize::try_from(v["startByte"].as_u64()?).ok()?;
    let b=usize::try_from(v["endByte"].as_u64()?).ok()?;
    if a>=b||b>raw.len()||!raw.is_char_boundary(a)||!raw.is_char_boundary(b){return None;}
    Some((geometry.utf16(a),geometry.utf16(b)))
}
// Consume the chosen common composition's original competitive scores.
// Never reconstruct target positions from selected recipient/item indices.
// Fixed, shared, incomplete, or incompatible competitions have no
// comparable categorical distribution and remain on the baseline route.
fn common_sample(raw:&str,geometry:&super::SourceGeometry<'_>,units:&[u16],out:&Value,o:&Value)
    ->Option<ProbabilitySample>{
    if out["recognitionComplete"]==false||out["decisionTrace"]["complete"]!=true{return None;}
    let source=observations::position(units,&o["source"])?;
    let target=observations::position(units,&o["finalAnchor"])?;
    let task=o["task"].as_str()?;
    let entries=out["decisionTrace"]["entries"].as_array()?;
    let matching=|v:&Value|byte_span(raw,geometry,v)==Some(source);
    let mut candidates=Vec::new();
    match task{
        "recipient_ownership"=>{
            let mut found=entries.iter().filter(|v|v["kind"]=="recipientOwner"&&matching(v));
            let entry=found.next()?;
            if found.next().is_some()||entry["sourceKind"]!=o["sourceKind"]||
                !entry["constraint"].is_null()||entry["confirmationBlocker"]=="competing_contact_record_explanations"{
                return None;
            }
            let scores=entry["candidateScores"].as_array()?;
            let anchors=entry["candidateAnchors"].as_array()?;
            if scores.len()!=anchors.len(){return None;}
            for (a,score) in anchors.iter().zip(scores){
                if a["kind"]!="name"{return None;}
                candidates.push((byte_span(raw,geometry,a)?,score.as_i64()?));
            }
        }
        "product_ownership"=>{
            for entry in entries.iter().filter(|v|v["kind"]=="productOwner"&&matching(v)){
                let a=&entry["candidateAnchor"];
                if entry["constrained"]!=false||a["kind"]!="name"||entry["scoreRole"]!="competitive"{return None;}
                candidates.push((byte_span(raw,geometry,a)?,entry["normalizedScore"].as_i64()?));
            }
        }
        "quantity_link"=>{
            let mut group=None;
            for entry in entries.iter().filter(|v|matches!(v["kind"].as_str(),
                Some("quantityLink"|"detachedQuantityLink"))&&matching(v)){
                if entry["common"]!=false||entry["explicitEach"]!=false{return None;}
                if entry["eligible"]!=true||entry["dominatedByDeclaredOrder"]==true{continue;}
                let key=(entry["recipient"].as_u64()?,entry["kind"].as_str()?);
                if group.is_some_and(|prior|prior!=key){return None;}
                group=Some(key);
                candidates.push((byte_span(raw,geometry,&entry["candidateProduct"])?,
                    entry["normalizedScore"].as_i64()?));
            }
        }
        _=>return None,
    }
    if candidates.len()<2||candidates.len()>4097{return None;}
    let mut unique=BTreeSet::new();
    let mut labels=Vec::new();
    for &(a,_) in &candidates{
        if !unique.insert(a){return None;}
        labels.push(observations::relationship_label(out,source,a,task)?);
    }
    if labels.iter().collect::<BTreeSet<_>>().len()!=labels.len(){return None;}
    let truth=candidates.iter().position(|&(a,_)|a==target)?;
    if o["finalCandidates"]!=json!([labels[truth]]){return None;}
    let base=base_distribution(&candidates.iter().map(|&(_,score)|score).collect::<Vec<_>>())?;
    Some(ProbabilitySample{base,labels,truth,strong:o["outcome"]=="explicit_correction_observed",
        baseline_confirmed:observations::replay_agreement(raw,out,o),blended_confirmed:None,feature_confirmed:None})
}
fn base_distribution(scores:&[i64])->Option<Vec<f64>>{
    let max=*scores.iter().max()? as f64;
    let mut base=scores.iter().map(|&score|
        ((score as f64-max)/weights::SCALE as f64).exp()).collect::<Vec<_>>();
    let sum=base.iter().sum::<f64>();
    for x in &mut base{*x/=sum;}
    probability::valid_distribution(&base,scores.len()).then_some(base)
}
// Trial support distribution. These are not occurrence probabilities:
// the neutral pseudocount and relative weak credit are diagnostic
// hypotheses, fitted/checked only on disjoint calibration/validation.
fn learning_distribution(labels:&[String],counts:&Supports,weak:f64)->Option<Vec<f64>>{
    if !labels.iter().any(|k|counts.contains_key(k)){return None;}
    let mut v=labels.iter().map(|k|counts.get(k).map_or(1.0,|c|
        (1.0+c.positive as f64+weak*c.weak as f64)/(1.0+c.negative as f64))).collect::<Vec<_>>();
    let sum=v.iter().sum::<f64>();
    for p in &mut v{*p/=sum;}
    probability::valid_distribution(&v,labels.len()).then_some(v)
}
#[derive(Default)]
struct ProbabilityOrder{
    samples:Vec<ProbabilitySample>,
    eligible:[usize;2],
    baseline_correct:[usize;2],
}
fn probability_order(entry:&Value,ctx:&RelationContext<'_>,catalogs:&FrozenCatalogs<'_>,
    blend:Option<BlendSpec<'_>>,feature:Option<weights::Profile>)->Result<ProbabilityOrder,String>{
    let (raw,state,client)=frozen_input(entry,ctx.pattern,catalogs)?;
    let order=&entry["sourceOrder"];
    let compared=verified_comparison(order)?;
    if ctx.client.is_some()&&learning_context::client_context(order,&compared).as_deref()!=ctx.client{
        return Err("검증된 거래처 문맥 불일치".into());
    }
    let state=super::reception_state(state)?;
    // Baseline, feature-weight trial and blended trial use one discovered
    // graph. Only the held-out order is replayed with the fitted policy;
    // its observations never enter the fitting counts.
    let units=raw.encode_utf16().collect::<Vec<_>>();
    let geometry=super::SourceGeometry::new(raw);
    let observations=compared["observations"].as_array().into_iter().flatten()
        .filter(|o|ctx.matches(o)).collect::<Vec<_>>();
    let mut result=ProbabilityOrder::default();
    let mut sample_indices=Vec::new();
    let mut pattern_ok=true;
    let mut profiles=vec![weights::BASELINE];
    let feature_index=feature.map(|profile|{let i=profiles.len();profiles.push(profile);i});
    let blend_index=blend.map(|_|{let i=profiles.len();profiles.push(weights::BASELINE);i});
    super::replay_common_profiles_inner(raw,&state,client.as_ref(),&profiles,true,blend,|i,out|{
        if out["documentStructure"]["pattern"]!=*ctx.pattern{pattern_ok=false;return;}
        if i==0{
            for (j,o) in observations.iter().enumerate(){
                let label=usize::from(o["outcome"]=="explicit_correction_observed");
                result.eligible[label]+=1;
                result.baseline_correct[label]+=usize::from(observations::replay_agreement(raw,out,o));
                if let Some(sample)=common_sample(raw,&geometry,&units,out,o){
                    sample_indices.push(j);result.samples.push(sample);
                }
            }
        }else{
            for (sample,&j) in result.samples.iter_mut().zip(&sample_indices){
                let correct=observations::replay_agreement(raw,out,observations[j]);
                if Some(i)==feature_index{sample.feature_confirmed=Some(correct);}
                if Some(i)==blend_index{sample.blended_confirmed=Some(correct);}
            }
        }
    })?;
    if !pattern_ok{return Err("고정 패턴 재현 불가".into());}
    Ok(result)
}
type Calibration=(f64,f64);
fn transformed(p:&[f64],(t,s):Calibration)->Vec<f64>{probability::shadow_transform(p,t,s)}
struct ProbabilityFit{
    base:Calibration,
    learning:Calibration,
    weak:f64,
    blend:f64,
}
#[derive(Clone,Copy)]
pub(super) struct BlendSpec<'a>{
    pattern:&'a Value,task:&'a str,kind:&'a str,counts:&'a Supports,fit:&'a ProbabilityFit,
}
// One transient policy over the existing feature projection. It neither
// discovers candidates nor invents a confirmation rule.
pub(super) struct BlendReplay<'a>{
    spec:BlendSpec<'a>,first:Value,
}
impl<'a> BlendReplay<'a>{
    pub(super) fn new(spec:BlendSpec<'a>,structure:Value)->Option<Self>{
        if structure["pattern"]!=*spec.pattern{return None;}
        Some(Self{spec,first:json!({"documentStructure":structure})})
    }
    pub(super) fn structure(&self)->&Value{&self.first["documentStructure"]}
    pub(super) fn applies(&self,task:&str,kind:&str)->bool{
        self.spec.task==task&&self.spec.kind==kind&&self.spec.fit.blend>0.0
    }
    // None: keep native recommendation; Some(None): tied recommendation.
    // Endpoints are exact existing byte spans, projected to UTF-16 by
    // the same common geometry used for the frozen relationship labels.
    pub(super) fn rank(&self,task:&str,kind:&str,geometry:&super::SourceGeometry<'_>,
        source:(usize,usize),targets:impl Iterator<Item=((usize,usize),i64)>)->Option<Option<usize>>{
        if !self.applies(task,kind){return None;}
        let source=(geometry.utf16(source.0),geometry.utf16(source.1));
        let mut labels=Vec::new();let mut scores=Vec::new();
        let mut unique=BTreeSet::new();
        for (span,score) in targets{
            let target=(geometry.utf16(span.0),geometry.utf16(span.1));
            let label=observations::relationship_label(&self.first,source,target,task)?;
            if !unique.insert(label.clone()){return None;}
            labels.push(label);scores.push(score);
        }
        if labels.len()<2||labels.len()>4097{return None;}
        let base=base_distribution(&scores)?;
        let learned=learning_distribution(&labels,self.spec.counts,self.spec.fit.weak)?;
        let combined=combined_distribution(&base,&learned,self.spec.fit);
        let max=combined.iter().copied().reduce(f64::max)?;
        Some(super::unique_candidate(combined.iter().enumerate().filter_map(|(i,&v)|(v==max).then_some(i))))
    }
}
fn combined_distribution(base:&[f64],learning:&[f64],fit:&ProbabilityFit)->Vec<f64>{
    probability::blend_distribution(&transformed(base,fit.base),&transformed(learning,fit.learning),fit.blend)
}
fn fit_calibration(orders:&[ProbabilityOrder],counts:&Supports)->Option<ProbabilityFit>{
    // Reuse the retained temperature/smoothing search and blend grid.
    // Count independent orders, not rows; no fitting on validation.
    let mut base=probability::ShadowFit::default();
    let mut fits:[probability::ShadowFit;3]=Default::default();
    let weak_trials=[0.0,0.5,1.0];
    for order in orders{
        // Basic calibration is independent of learned coverage.
        base.add_order(&order.samples.iter().map(|s|probability::ShadowCalibrationSample{
            distribution:s.base.clone(),actual:s.truth}).collect::<Vec<_>>());
        for (fit,&weak) in fits.iter_mut().zip(&weak_trials){
            fit.add_order(&order.samples.iter().filter_map(|s|Some(probability::ShadowCalibrationSample{
                distribution:learning_distribution(&s.labels,counts,weak)?,actual:s.truth})).collect::<Vec<_>>());
        }
    }
    let base=base.parameters()?;
    let mut best:Option<(f64,Calibration,f64)>=None;
    for (fit,&weak) in fits.iter().zip(&weak_trials){
        let (p,loss)=fit.parameters_with_loss()?;
        if best.as_ref().is_none_or(|(_,_,old)|loss+1e-10<*old){best=Some((weak,p,loss));}
    }
    let (weak,learning,_)=best?;
    let mut fit=probability::BlendFit::default();
    for order in orders{
        fit.add_order(&order.samples.iter().filter_map(|s|Some(probability::BlendSample{
            legacy:transformed(&s.base,base),
            shadow:transformed(&learning_distribution(&s.labels,counts,weak)?,learning),
            actual:s.truth})).collect::<Vec<_>>());
    }
    Some(ProbabilityFit{base,learning,weak,blend:fit.weight()?})
}
#[derive(Default)]
struct ProbabilityMetrics{
    eligible:usize,baseline_correct:usize,paired:usize,
    base_rank_correct:usize,blend_rank_correct:usize,paired_baseline_confirmed:usize,
    blended_confirmed:usize,blended_decisions:usize,feature_confirmed:usize,feature_decisions:usize,
    base_loss:f64,blend_loss:f64,orders:usize,base_macro:f64,blend_macro:f64,
}
fn correct_rank(p:&[f64],truth:usize)->bool{
    p.iter().enumerate().all(|(i,&v)|i==truth||p[truth]>v)
}
impl ProbabilityMetrics{
    fn add_order(&mut self,order:&ProbabilityOrder,counts:&Supports,fit:Option<&ProbabilityFit>,strong:bool){
        let i=usize::from(strong);
        self.eligible+=order.eligible[i];self.baseline_correct+=order.baseline_correct[i];
        let Some(fit)=fit else{return;};
        let mut n=0;
        let mut a_loss=0.0;let mut b_loss=0.0;
        for s in order.samples.iter().filter(|s|s.strong==strong){
            let Some(l)=learning_distribution(&s.labels,counts,fit.weak)else{continue;};
            let a=transformed(&s.base,fit.base);
            let b=combined_distribution(&s.base,&l,fit);
            self.paired_baseline_confirmed+=usize::from(s.baseline_confirmed);
            if let Some(correct)=s.blended_confirmed{
                self.blended_decisions+=1;self.blended_confirmed+=usize::from(correct);
            }
            if let Some(correct)=s.feature_confirmed{
                self.feature_decisions+=1;self.feature_confirmed+=usize::from(correct);
            }
            self.base_rank_correct+=usize::from(correct_rank(&a,s.truth));
            self.blend_rank_correct+=usize::from(correct_rank(&b,s.truth));
            a_loss+=probability::multiclass_brier(&a,s.truth);
            b_loss+=probability::multiclass_brier(&b,s.truth);n+=1;
        }
        if n>0{
            self.paired+=n;self.orders+=1;self.base_loss+=a_loss;self.blend_loss+=b_loss;
            self.base_macro+=a_loss/n as f64;self.blend_macro+=b_loss/n as f64;
        }
    }
    fn wire(&self)->Value{
        let mean=|sum:f64,n:usize|(n>0).then(||sum/n as f64);
        json!({"eligible":self.eligible,"baselineConfirmedAgreement":mean(self.baseline_correct as f64,self.eligible),
            "paired":self.paired,"uncovered":self.eligible-self.paired,"pairedOrders":self.orders,
            "pairedBaselineConfirmedAgreement":mean(self.paired_baseline_confirmed as f64,self.paired),
            "pairedCombinedConfirmedAgreement":mean(self.blended_confirmed as f64,self.blended_decisions),
            "pairedFeatureConfirmedAgreement":mean(self.feature_confirmed as f64,self.feature_decisions),
            "combinedDecisionSamples":self.blended_decisions,"featureDecisionSamples":self.feature_decisions,
            "baseRankAgreement":mean(self.base_rank_correct as f64,self.paired),
            "combinedRankAgreement":mean(self.blend_rank_correct as f64,self.paired),
            "baseBrier":mean(self.base_loss,self.paired),"combinedBrier":mean(self.blend_loss,self.paired),
            "baseOrderMacroBrier":mean(self.base_macro,self.orders),
            "combinedOrderMacroBrier":mean(self.blend_macro,self.orders)})
    }
}
// Eligibility for the new probability experiment. The old diagnostic
// feature profile API retains its historical two-cohort behavior.
fn probability_input_eligible(entry:&Value,pattern:&Value,start:&Date,end:&Date,catalogs:&FrozenCatalogs<'_>)->bool{
    let o=&entry["sourceOrder"];
    let first=&o["confirmationSnapshot"]["recognitionBaseline"]["initialAnalysis"];
    frozen_input(entry,pattern,catalogs).is_ok()&&o["confirmationSnapshot"]["at"]==o["confirmedAt"]&&
        first["recognitionComplete"]!=false&&first["senderReview"]["released"]!=true&&
        first["documentStructure"]["learningSourceEvidence"]["version"].as_u64()==
            Some(super::features::LEARNING_SOURCE_EVIDENCE_VERSION)&&
        o["recognitionAuditEvents"].as_array().is_some_and(|events|events.iter().all(|event|
            date(&event["at"]).is_some_and(|at|*start<=at&&at<=*end)))
}
pub(super) fn fit_probabilities(payload:&Value)->Result<Value,String>{
    fit_probability_replay(payload,None)
}
fn fit_probability_replay(payload:&Value,feature:Option<weights::Profile>)->Result<Value,String>{
    let catalogs=frozen_catalogs(payload)?;
    let pattern=&payload["pattern"];
    if !matches!(pattern["version"].as_u64(),Some(1|2|3))||
        !pattern["roles"].as_array().is_some_and(|a|!a.is_empty()&&a.len()<=4096&&
            a.iter().all(|v|v.as_u64().is_some_and(|x|(1..=31).contains(&x)))){
        return Err("단일 학습 패턴 필요".into());
    }
    let ctx=relation_context(payload,pattern)?;
    let (task,kind,client)=(ctx.task,ctx.kind,ctx.client);
    let calibration=date(&payload["calibrationFrom"]).ok_or("보정 시작 시각 누락")?;
    let validation=date(&payload["validationFrom"]).ok_or("검증 시작 시각 누락")?;
    let as_of=date(&payload["evaluationAsOf"]).ok_or("검증 종료 시각 누락")?;
    if calibration>=validation||validation>=as_of{return Err("학습·보정·검증 시각 순서 오류".into());}
    let orders=payload["orders"].as_array().ok_or("확정 주문 목록 누락")?;
    let mut ids=BTreeSet::new();
    let mut training=Vec::new();let mut calibrating=Vec::new();let mut testing=Vec::new();
    let mut excluded=0usize;
    for e in orders{
        let o=&e["sourceOrder"];
        let id=o["id"].as_str().filter(|s|!s.is_empty()).ok_or("주문 ID 누락")?;
        if !ids.insert(id){return Err("중복 주문".into());}
        if o["confirmationSnapshot"]["recognitionBaseline"]["initialAnalysis"]["documentStructure"]["pattern"]!=*pattern{
            return Err("서로 다른 패턴을 함께 학습할 수 없습니다.".into());
        }
        let (Some(start),Some(end))=(date(&e["analysisAt"]),date(&o["confirmedAt"]))else{excluded+=1;continue;};
        let Some(part)=cohort(&start,&end,&calibration,&validation,&as_of)else{excluded+=1;continue;};
        if !probability_input_eligible(e,pattern,&start,&end,&catalogs){excluded+=1;continue;}
        match part{Cohort::Training=>training.push(e),Cohort::Calibration=>calibrating.push(e),
            Cohort::Validation=>testing.push(e)}
    }
    let mut support=Supports::new();let mut trained=0usize;
    for e in training{
        match add_training(&e["sourceOrder"],&ctx,&mut support){
            Ok(true)=>trained+=1,
            Ok(false)=>excluded+=1,
            Err(err)=>return Err(err),
        }
    }
    let mut calibration_orders=Vec::new();
    for e in calibrating{
        match probability_order(e,&ctx,&catalogs,None,None){Ok(order)=>calibration_orders.push(order),Err(_)=>excluded+=1}
    }
    let fit=fit_calibration(&calibration_orders,&support);
    let mut metrics=[ProbabilityMetrics::default(),ProbabilityMetrics::default()];
    let mut validated=0usize;
    let blend=fit.as_ref().map(|fit|BlendSpec{pattern,task,kind,counts:&support,fit});
    for e in testing{
        match probability_order(e,&ctx,&catalogs,blend,feature){
            Ok(order)=>{
                validated+=1;
                for (i,m) in metrics.iter_mut().enumerate(){m.add_order(&order,&support,fit.as_ref(),i==1);}
            }
            Err(_)=>excluded+=1,
        }
    }
    let proposal=fit.as_ref().map(|f|json!({"base":{"temperature":f.base.0,"smoothing":f.base.1},
        "learning":{"temperature":f.learning.0,"smoothing":f.learning.1,"weakWeight":f.weak},
        "candidateBlendWeight":f.blend,"supportTrial":"neutral_unit_positive_over_negative_v1"}));
    Ok(json!({"status":"diagnostic_only","pattern":pattern,"task":task,"sourceKind":kind,"clientId":client,
        "trainingOrders":trained,"calibrationOrders":calibration_orders.len(),"validationOrders":validated,
        "excludedOrders":excluded,"proposal":proposal,
        "holdout":{"unchangedProxy":metrics[0].wire(),"explicitCorrection":metrics[1].wire()},
        "historicalProvenanceVerified":false,"representativeLabelsVerified":false,
        "rankingOnly":metrics.iter().all(|m|m.blended_decisions==0),
        "featureComparisonOperation":"fit_common_weight_profile","sharedFeatureDecisionReplay":feature.is_some(),
        "approved":false,"decisionChanged":false,"activeBlendWeight":0.0,
        "eligibleForAutomaticDecision":false}))
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn choose_uses_human_corrections_and_does_not_trade_weak_regression(){
        let t=|strong,weak|{let mut x=Tally::default();x.add(&Tally{
            strong_ok:strong,strong_n:2,weak_ok:weak,weak_n:2,..Tally::default()});x};
        assert_eq!(choose(&[t(0,2),t(2,1),t(1,2),t(1,2)]),2);
        assert_eq!(choose(&[t(1,2),t(1,2)]),0);
        assert_eq!(choose(&[Tally::default(),t(2,2)]),0);
    }
    #[test]
    fn common_profile_replay_preserves_baseline_and_frozen_pattern(){
        let raw="수취인: 김가상\n서울특별시 마포구 월드컵로 20\nGT-1 2개";
        let state=json!({"products":[{"id":"p","code":"GT-1","name":"GT-1","active":true,
            "variants":[{"id":"v","color":"Black"}]}],"aliases":[],"clients":[]});
        let baseline=super::super::analyze(raw,&state,None).unwrap();
        let trials=weights::training_trials();
        let mut n=0;
        super::super::replay_common_profiles(raw,&state,None,&trials,|i,out|{
            if i==0{assert_eq!(out,&baseline);}
            assert_eq!(out["documentStructure"],baseline["documentStructure"]);
            n+=1;
        }).unwrap();
        assert_eq!(n,trials.len());
        assert!(n>4);
    }
    #[test]
    fn probability_cohorts_are_disjoint_and_do_not_cross_boundaries(){
        let d=|day:u32|date(&json!(format!("2026-01-{day:02}T00:00:00Z"))).unwrap();
        let group=|a,b|cohort(&d(a),&d(b),&d(10),&d(20),&d(30));
        assert_eq!(group(1,9),Some(Cohort::Training));
        assert_eq!(group(10,19),Some(Cohort::Calibration));
        assert_eq!(group(20,29),Some(Cohort::Validation));
        for (a,b) in [(1,10),(9,11),(11,20),(19,21),(20,30),(1,1),(2,1)]{
            assert_eq!(group(a,b),None);
        }
        let payload=json!({"pattern":{"version":3,"roles":[1,2]},
            "task":"recipient_ownership","sourceKind":"address","orders":[],
            "calibrationFrom":"2026-01-10T00:00:00Z",
            "validationFrom":"2026-01-20T00:00:00Z","evaluationAsOf":"2026-01-30T00:00:00Z"});
        let out=super::super::execute("fit_common_probability_profile",payload.clone()).unwrap();
        assert!(out["proposal"].is_null());
        assert_eq!(out["activeBlendWeight"],0.0);
        assert_eq!(out["approved"],false);
        let feature=fit(&payload).unwrap();
        assert_eq!(feature["relationContext"]["task"],"recipient_ownership");
        assert_eq!(feature["reservedCalibrationOrders"],0);
        assert_eq!(feature["approved"],false);
        let mut duplicate=payload;
        let entry=json!({"sourceOrder":{"id":"o","confirmationSnapshot":{"recognitionBaseline":
            {"initialAnalysis":{"documentStructure":{"pattern":{"version":3,"roles":[1,2]}}}}}}});
        duplicate["orders"]=json!([entry,entry]);
        assert!(fit_probabilities(&duplicate).unwrap_err().contains("중복 주문"));
    }

    #[test]
    fn recorded_catalog_digest_rejects_changed_content_even_at_the_same_revision(){
        let pattern=json!({"version":3,"roles":[1,2]});
        let mut catalog=json!({"revision":7,"products":[{"id":"p","code":"GT-1"}],
            "aliases":[],"clients":[{"id":"c","name":"가상"}]});
        let digest=catalog_input_digest(&catalog).unwrap();
        let mut entry=json!({"frozenState":catalog,"sourceOrder":{"learningActive":true,
            "confirmationSnapshot":{"raw":"원문","recognitionBaseline":{"initialAnalysis":{
                "documentStructure":{"pattern":pattern},"recognitionContext":{
                    "catalogRevision":7,"catalogInputDigest":digest}
            }}}}});
        assert!(frozen_input(&entry,&pattern,&FrozenCatalogs::new()).is_ok());
        let mut shared=entry.clone();
        let state=shared.as_object_mut().unwrap().remove("frozenState").unwrap();
        let mut payload=json!({"frozenCatalogs":{}});
        payload["frozenCatalogs"][&digest]=state;
        let catalogs=frozen_catalogs(&payload).unwrap();
        assert!(frozen_input(&shared,&pattern,&catalogs).is_ok());
        assert!(frozen_input(&shared,&pattern,&FrozenCatalogs::new()).is_err());
        payload["frozenCatalogs"][&digest]["products"][0]["code"]=json!("709");
        assert!(frozen_catalogs(&payload).is_err());
        catalog["revision"]=json!(8);
        catalog["confirmedTitleCounts"]=json!({"거래처":{"c":1}});
        entry["frozenState"]=catalog.clone();
        assert!(frozen_input(&entry,&pattern,&FrozenCatalogs::new()).is_ok());
        catalog["revision"]=json!(7);
        catalog["products"][0]["code"]=json!("709");
        entry["frozenState"]=catalog.clone();
        assert!(frozen_input(&entry,&pattern,&FrozenCatalogs::new()).is_err());
        catalog["products"][0]["code"]=json!("GT-1");
        catalog["clients"][0]["name"]=json!("변경");
        entry["frozenState"]=catalog;
        assert!(frozen_input(&entry,&pattern,&FrozenCatalogs::new()).is_err());
    }
    #[test]
    fn recorded_first_analysis_time_cannot_be_reassigned_to_another_cohort(){
        let pattern=json!({"version":3,"roles":[1,2]});
        let mut entry=json!({"analysisAt":"2026-01-01T00:00:00Z",
            "frozenState":{"revision":7},"sourceOrder":{"learningActive":true,
                "confirmationSnapshot":{"raw":"원문","recognitionBaseline":{"initialAnalysis":{
                    "documentStructure":{"pattern":pattern},
                    "recognitionContext":{"catalogRevision":7,"analysisAt":"2026-01-01T09:00:00+09:00"}
                }}}}});
        assert!(frozen_input(&entry,&pattern,&FrozenCatalogs::new()).is_ok());
        entry["analysisAt"]=json!("2026-01-11T00:00:00Z");
        assert!(frozen_input(&entry,&pattern,&FrozenCatalogs::new()).is_err());
        entry["sourceOrder"]["confirmationSnapshot"]["recognitionBaseline"]["initialAnalysis"]
            ["recognitionContext"]["analysisAt"]=json!("invalid");
        assert!(frozen_input(&entry,&pattern,&FrozenCatalogs::new()).is_err());
    }

    #[test]
    fn probability_fitting_uses_only_calibration_and_preserves_fallback(){
        // Mathematical fixture only; independent order and source
        // membership are exercised separately through the replay path.
        let order=|truth|ProbabilityOrder{
            samples:vec![ProbabilitySample{base:vec![0.9,0.1],
                labels:vec!["previous".into(),"next".into()],truth,strong:true,baseline_confirmed:truth==0,
                blended_confirmed:None,feature_confirmed:None}],
            eligible:[0,1],baseline_correct:[0,usize::from(truth==0)],
        };
        let mut support=Supports::new();
        support.insert("previous".into(),Support{weak:0,positive:0,negative:20});
        support.insert("next".into(),Support{weak:0,positive:20,negative:0});
        let calibration=(0..10).map(|_|order(1)).collect::<Vec<_>>();
        assert!(fit_calibration(&calibration,&Supports::new()).is_none());
        assert!(fit_calibration(&calibration[..1],&support).is_none());
        let fit=fit_calibration(&calibration,&support).unwrap();
        assert!(fit.blend>0.0);
        let mut metrics=ProbabilityMetrics::default();
        metrics.add_order(&order(0),&support,Some(&fit),true);
        assert_eq!(metrics.eligible,1);
        assert_eq!(metrics.paired,1);
        assert_eq!(metrics.base_rank_correct,1);
        assert_eq!(metrics.blend_rank_correct,0);
        assert_eq!(metrics.baseline_correct,1);
        assert_eq!(metrics.wire()["pairedBaselineConfirmedAgreement"],1.0);
        let mut missing=ProbabilityMetrics::default();
        missing.add_order(&order(1),&support,None,true);
        assert_eq!(missing.eligible,1);
        assert_eq!(missing.paired,0);
        assert!(missing.wire()["combinedBrier"].is_null());
        assert!(missing.wire()["pairedBaselineConfirmedAgreement"].is_null());
    }
    #[test]
    fn probability_samples_use_common_score_coordinates_not_selected_rows(){
        let raw=concat!("수취인: 김가상\n서울특별시 마포구 월드컵로 20\n010-1234-5678\n",
            "메모: 문 앞\n메모: 평일 배송\n메모: 경비실\n메모: 부재 시 연락\n",
            "경기도 성남시 분당구 불정로 6\n수취인: 박가상");
        let state=json!({"products":[],"aliases":[],"clients":[]});
        let out=super::super::analyze_with_trace(raw,&state,None,true).unwrap();
        let geometry=super::super::SourceGeometry::new(raw);
        let units=raw.encode_utf16().collect::<Vec<_>>();
        let span=|token:&str|{
            let a=raw.find(token).unwrap();
            json!({"start":geometry.utf16(a),"end":geometry.utf16(a+token.len())})
        };
        let o=json!({"task":"recipient_ownership","sourceKind":"address",
            "source":span("경기도 성남시 분당구 불정로 6"),"finalAnchor":span("박가상"),
            "finalCandidates":["next"],"outcome":"unchanged_observed"});
        let sample=common_sample(raw,&geometry,&units,&out,&o).expect("competitive address relation");
        assert_eq!(sample.labels.len(),2);
        assert_eq!(sample.labels[sample.truth],"next");
        assert!(correct_rank(&sample.base,sample.truth));
        // The math is not an alternative recognition dispatcher.
        let plain=super::super::analyze(raw,&state,None).unwrap();
        assert_eq!(out["recipients"],plain["recipients"]);
        assert!(plain.get("decisionTrace").is_none());
        let pattern=&out["documentStructure"]["pattern"];
        let mut support=Supports::new();
        support.insert("previous".into(),Support{weak:0,positive:100,negative:0});
        support.insert("next".into(),Support{weak:0,positive:0,negative:100});
        let force_trial=ProbabilityFit{base:(1.0,0.0),learning:(1.0,0.0),weak:0.0,blend:1.0};
        let spec=BlendSpec{pattern,task:"recipient_ownership",kind:"address",counts:&support,fit:&force_trial};
        let mut replays=Vec::new();
        super::super::replay_common_profiles_inner(raw,&state,None,
            &[weights::BASELINE,weights::BASELINE],true,Some(spec),|_,v|replays.push(v.clone())).unwrap();
        assert_eq!(replays.len(),2);
        assert_eq!(replays[0]["recipients"],out["recipients"]);
        assert_eq!(replays[0]["documentStructure"],replays[1]["documentStructure"]);
        assert!(replays[1]["decisionTrace"]["entries"].as_array().unwrap().iter().any(|v|
            v["kind"]=="recipientOwner"&&v["probabilityRecommendationApplied"]==true));
        // Existing recipient composition conflict/confirmation policy is
        // still the consumer; the probability recommendation is not a
        // command to assign the field.
        for v in replays[1]["decisionTrace"]["entries"].as_array().unwrap().iter().filter(|v|
            v["kind"]=="recipientOwner"&&v["probabilityRecommendationApplied"]==true){
            if !v["confirmationBlocker"].is_null(){assert!(v["selected"].is_null());}
        }
        let mut corrupted=out.clone();
        for v in corrupted["decisionTrace"]["entries"].as_array_mut().unwrap(){
            if v["kind"]=="recipientOwner"{v["candidateAnchors"]=json!([]);}
        }
        assert!(common_sample(raw,&geometry,&units,&corrupted,&o).is_none());

        // End-to-end diagnostic fixture: native recognition, frozen
        // confirmation, existing observation/contribution verification,
        // three disjoint cohorts, calibration and held-out ranking.
        // Repeated synthetic orders exercise plumbing, not independent
        // production accuracy or a minimum sample approval rule.
        let mut frozen=plain;
        frozen["recognitionContext"]=json!({"catalogRevision":1});
        let pattern=frozen["documentStructure"]["pattern"].clone();
        let mut catalog=state.clone();catalog["revision"]=json!(1);
        let entry=|day:u32|{
            let start=format!("2026-01-{day:02}T00:00:00Z");
            let end=format!("2026-01-{day:02}T00:01:00Z");
            json!({"analysisAt":start,"frozenState":catalog,
                "sourceOrder":{"id":format!("fixture-{day}"),"confirmedAt":end,
                    "learningActive":true,"recognitionAuditEvents":[],
                    "confirmationSnapshot":{"raw":raw,"at":end,"recipients":frozen["recipients"],
                        "recognitionBaseline":{"schemaVersion":1,"auditEventIds":[],"initialAnalysis":frozen}}}})
        };
        let orders=std::iter::once(1).chain(10..=20).map(entry).collect::<Vec<_>>();
        let request=json!({"pattern":pattern,"task":"recipient_ownership","sourceKind":"address",
            "calibrationFrom":"2026-01-10T00:00:00Z",
            "validationFrom":"2026-01-20T00:00:00Z",
            "evaluationAsOf":"2026-01-30T00:00:00Z","orders":orders});
        let report=super::super::execute("fit_common_probability_profile",request.clone()).unwrap();
        assert_eq!(report["trainingOrders"],1);
        assert_eq!(report["calibrationOrders"],10);
        assert_eq!(report["validationOrders"],1);
        assert!(!report["proposal"].is_null());
        assert!(report["holdout"]["unchangedProxy"]["paired"].as_u64().is_some_and(|n|n>0));
        let held=&report["holdout"]["unchangedProxy"];
        assert_eq!(held["combinedDecisionSamples"],held["paired"]);
        assert!(held["pairedCombinedConfirmedAgreement"].is_number());
        let both=fit_both(&request).unwrap();
        let paired=&both["probability"]["holdout"]["unchangedProxy"];
        assert!(paired["paired"].as_u64().is_some_and(|n|n>0));
        assert_eq!(paired["combinedDecisionSamples"],paired["paired"]);
        assert_eq!(paired["featureDecisionSamples"],paired["paired"]);
        assert!(paired["pairedFeatureConfirmedAgreement"].is_number());
        assert_eq!(both["feature"]["validationSharedWithProbability"],true);
        assert_eq!(report["activeBlendWeight"],0.0);
        assert_eq!(report["approved"],false);
    }
    #[test]
    fn insufficient_data_does_not_authorize_profile(){
        let r=fit(&json!({"pattern":{"version":2,"roles":[1]},
            "validationFrom":"2026-01-02T00:00:00Z","evaluationAsOf":"2026-01-03T00:00:00Z","orders":[]})).unwrap();
        assert_eq!(r["chosenParameters"],r["baselineParameters"]);
        assert_eq!(r["approved"],false);
        assert_eq!(r["decisionChanged"],false);
    }
}
