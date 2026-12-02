//! Diagnostic profile fitting, not an independent classifier or approval route.
//! One pattern per request; truth from verified confirmation observations.
//! All trials reuse the native common graph. Caller-supplied catalog and
//! timestamps cannot certify historical provenance.
use serde_json::{json,Value};
use std::collections::BTreeSet;
use super::{observations,weights};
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
fn collect_order(entry:&Value,pattern:&Value,profiles:&[weights::Profile])->Result<Vec<Tally>,String>{
    let source=&entry["sourceOrder"];
    if source["learningActive"]!=true||source["deletedAt"].as_str().is_some_and(|v|!v.is_empty()){
        return Err("비활성 주문".into());
    }
    let snapshot=&source["confirmationSnapshot"];
    let first=&snapshot["recognitionBaseline"]["initialAnalysis"];
    if first["documentStructure"]["pattern"]!=*pattern{return Err("다른 패턴의 자료".into());}
    let raw=snapshot["raw"].as_str().filter(|s|!s.trim().is_empty()).ok_or("원문 누락")?;
    let state=&entry["frozenState"];
    let revision=&first["recognitionContext"]["catalogRevision"];
    if revision.is_null()||revision!=&state["revision"]{return Err("동일 카탈로그 개정 확인 불가".into());}
    let state=super::reception_state(state)?;
    let client=first["recognitionContext"]["clientId"].as_str().map(|id|
        json!({"id":id,"orderType":first["recognitionContext"]["orderType"]}));
    // Historical edits lack a timestamped frozen reconstruction. Existing
    // learning ledger remains intact; do not use later knowledge for fit.
    if source["postConfirmationEdits"].as_array().is_some_and(|v|!v.is_empty())
        ||source.get("currentRecipients").is_some(){return Err("확정 후 정정 시점 재현 불가".into());}
    let compared=observations::compare(source)?;
    if compared["status"]!="compared"||compared["auditCoverage"]!="verified_manifest"{
        return Err("검증된 정정 이력 누락".into());
    }
    let labels=compared["observations"].as_array().ok_or("검증 관측 누락")?.iter()
        .filter(|o|o["eligibleForCandidateLearning"]==true&&
            matches!(o["outcome"].as_str(),Some("explicit_correction_observed"|"unchanged_observed")))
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
    let pattern=&payload["pattern"];
    if !matches!(pattern["version"].as_u64(),Some(1|2|3))||
        !pattern["roles"].as_array().is_some_and(|a|!a.is_empty()&&a.len()<=4096&&
            a.iter().all(|v|v.as_u64().is_some_and(|x|(1..=31).contains(&x)))){
        return Err("단일 학습 패턴 필요".into());
    }
    let cutoff=date(&payload["validationFrom"]).ok_or("검증 시작 시각 누락")?;
    let as_of=date(&payload["evaluationAsOf"]).ok_or("검증 종료 시각 누락")?;
    if cutoff>=as_of{return Err("학습·검증 시각 순서 오류".into());}
    let orders=payload["orders"].as_array().ok_or("확정 주문 목록 누락")?;
    let profiles=weights::training_trials();
    let mut ids=BTreeSet::new();
    let mut train=vec![Tally::default();profiles.len()];
    let mut test=Vec::new();
    let mut excluded=0usize;
    for e in orders{
        let o=&e["sourceOrder"];
        let id=o["id"].as_str().filter(|v|!v.is_empty()).ok_or("주문 ID 누락")?;
        if !ids.insert(id){return Err("중복 주문".into());}
        if o["confirmationSnapshot"]["recognitionBaseline"]["initialAnalysis"]["documentStructure"]["pattern"]!=*pattern{
            return Err("서로 다른 패턴을 함께 학습할 수 없습니다.".into());
        }
        let (Some(start),Some(end))=(date(&e["analysisAt"]),date(&o["confirmedAt"]))else{excluded+=1;continue;};
        if start>=end||end>=as_of{excluded+=1;continue;}
        if start>=cutoff{test.push(e);continue;}
        if end>=cutoff{excluded+=1;continue;}
        match collect_order(e,pattern,&profiles){
            Ok(local)=>for (t,l) in train.iter_mut().zip(&local){t.add(l);},
            Err(_)=>excluded+=1,
        }
    }
    let selected=choose(&train);
    let pair=[profiles[0],profiles[selected]];
    let mut validation=[Tally::default(),Tally::default()];
    for e in test{
        match collect_order(e,pattern,&pair){
            Ok(local)=>for (t,l) in validation.iter_mut().zip(&local){t.add(l);},
            Err(_)=>excluded+=1,
        }
    }
    Ok(json!({"status":"diagnostic_only","pattern":pattern,
        "trialCount":profiles.len(),"search":"finite_single_and_joint_feature_trials_v1",
        "globalOptimumClaimed":false,"chosenParameters":weights::parameters(profiles[selected]),
        "baselineParameters":weights::parameters(profiles[0]),
        "changedParameters":selected!=0,"training":{"baseline":train[0].wire(),"candidate":train[selected].wire()},
        "holdout":{"baseline":validation[0].wire(),"candidate":validation[1].wire()},
        "excludedOrders":excluded,"historicalProvenanceVerified":false,
        "approved":false,"decisionChanged":false,"eligibleForAutomaticDecision":false}))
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
    fn insufficient_data_does_not_authorize_profile(){
        let r=fit(&json!({"pattern":{"version":2,"roles":[1]},
            "validationFrom":"2026-01-02T00:00:00Z","evaluationAsOf":"2026-01-03T00:00:00Z","orders":[]})).unwrap();
        assert_eq!(r["chosenParameters"],r["baselineParameters"]);
        assert_eq!(r["approved"],false);
        assert_eq!(r["decisionChanged"],false);
    }
}
