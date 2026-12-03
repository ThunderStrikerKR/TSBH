//! Pattern-isolated contribution projection. Reuses the previous
//! source-grounded audit comparison and per-order normalized counters.
//! All structure comes from the current common candidate feature module.
use serde_json::{json,Value};
use std::collections::{BTreeMap,BTreeSet};
const FEATURE_VERSION:u32=2;
fn rows(v:&Value)->impl Iterator<Item=&Value>{v.as_array().into_iter().flatten()}
#[derive(Default)]
struct FieldCounts{
    observations:u64,
    orders:u64,
    weak_orders:u64,
    explicit_orders:u64,
    explicit_corrections:u64,
    pending:u64,
    unresolved:u64,
    weak:BTreeMap<String,u64>,
    positive:BTreeMap<String,u64>,
    negative:BTreeMap<String,u64>,
    weak_candidate_orders:BTreeMap<String,u64>,
    positive_candidate_orders:BTreeMap<String,u64>,
    negative_candidate_orders:BTreeMap<String,u64>,
}
impl FieldCounts{
    fn add_observation(&mut self,o:&Value){
        self.observations+=1;
        let one=|key:&str|o[key].as_array().filter(|v|v.len()==1)
            .and_then(|v|v[0].as_str()).filter(|v|!v.trim().is_empty());
        match o["outcome"].as_str(){
            Some("unchanged_observed") if o["eligibleForCandidateLearning"]==true=>{
                if let Some(v)=one("finalCandidates"){*self.weak.entry(v.to_owned()).or_default()+=1;}
                else{self.unresolved+=1;}
            }
            Some("explicit_correction_observed") if o["eligibleForCandidateLearning"]==true=>{
                if let (Some(old),Some(new))=(one("negativeCandidates"),one("positiveCandidates")){
                    if old!=new{
                        *self.negative.entry(old.to_owned()).or_default()+=1;
                        *self.positive.entry(new.to_owned()).or_default()+=1;
                        self.explicit_corrections+=1;
                    }else{self.unresolved+=1;}
                }else{self.unresolved+=1;}
            }
            Some("changed_requires_review")=>self.pending+=1,
            _=>self.unresolved+=1,
        }
    }
    fn add_order(&mut self,other:Self){
        self.observations+=other.observations;
        self.orders+=1;
        self.weak_orders+=u64::from(!other.weak.is_empty());
        self.explicit_orders+=u64::from(!other.positive.is_empty()||!other.negative.is_empty());
        self.explicit_corrections+=other.explicit_corrections;
        self.pending+=other.pending;
        self.unresolved+=other.unresolved;
        fn merge(total:&mut BTreeMap<String,u64>,orders:&mut BTreeMap<String,u64>,
            local:BTreeMap<String,u64>){
            for (candidate,n) in local{
                *orders.entry(candidate.clone()).or_default()+=1;
                *total.entry(candidate).or_default()+=n;
            }
        }
        merge(&mut self.weak,&mut self.weak_candidate_orders,other.weak);
        merge(&mut self.positive,&mut self.positive_candidate_orders,other.positive);
        merge(&mut self.negative,&mut self.negative_candidate_orders,other.negative);
    }
    fn wire(&self)->Value{
        json!({"observationCount":self.observations,"independentOrders":self.orders,
            "weakIndependentOrders":self.weak_orders,"explicitCorrectionOrders":self.explicit_orders,
            "weakUnchangedCount":self.weak.values().sum::<u64>(),
            "explicitCorrectionCount":self.explicit_corrections,
            "weakCandidates":self.weak,"explicitPositiveCandidates":self.positive,
            "explicitNegativeCandidates":self.negative,
            "weakCandidateOrders":self.weak_candidate_orders,
            "explicitPositiveCandidateOrders":self.positive_candidate_orders,
            "explicitNegativeCandidateOrders":self.negative_candidate_orders,
            "pendingCorrectionCount":self.pending,"unresolvedCount":self.unresolved,
            "eligibleForAutomaticDecision":false})
    }
}


fn one<'a>(o:&'a Value,key:&str)->Option<&'a str>{
    let v=o[key].as_array().filter(|v|v.len()==1)?;
    v[0].as_str().filter(|v|!v.is_empty())
}
fn eligible(o:&Value)->bool{
    o["eligibleForCandidateLearning"]==true&&
        matches!(o["outcome"].as_str(),Some("unchanged_observed"|"explicit_correction_observed"))
}
fn evidence(old:Value,new:Value,explicit:bool)->Option<Value>{
    let a=old.to_string();let b=new.to_string();
    if a==b{
        if explicit{return None;}
        return Some(json!({"outcome":"unchanged_observed","eligibleForCandidateLearning":true,
            "finalCandidates":[b]}));
    }
    explicit.then(||json!({"outcome":"explicit_correction_observed","eligibleForCandidateLearning":true,
        "negativeCandidates":[a],"positiveCandidates":[b]}))
}
fn client_context(order:&Value,compared:&Value)->Option<String>{
    let snapshot=&order["confirmationSnapshot"];
    let first=&compared["initialRecognition"];
    let id=first["clientId"].as_str().filter(|v|!v.is_empty())?;
    if first["clientBasis"]!="MANUAL"||compared["finalClientSelection"]!="MANUAL"
        ||compared["finalClientId"].as_str()!=Some(id)||snapshot["data"]["clientId"].as_str()!=Some(id){
        return None;
    }
    if !rows(&order["recognitionAuditEvents"]).filter(|e|e["sourceRaw"]==snapshot["raw"]&&
        e["initialAnalysis"]==snapshot["recognitionBaseline"]["initialAnalysis"])
        .all(|e|e["context"]["clientId"].as_str()==Some(id)&&e["context"]["clientSelection"]=="MANUAL"){return None;}
    Some(id.to_owned())
}
fn add(groups:&mut BTreeMap<String,FieldCounts>,pattern:&Value,task:&str,feature:&Value,
    o:&Value,client:Option<&str>){
    // No general-context fallback and no global task denominator. Every
    // stored fact, including client evidence, belongs to exactly one pattern.
    for client in std::iter::once(None).chain(client.into_iter().map(Some)){
        let key=json!({"pattern":pattern,"task":task,"feature":feature,"client":client}).to_string();
        groups.entry(key).or_default().add_observation(o);
    }
}
fn pattern(structure:&Value)->Option<&Value>{
    if structure["schemaVersion"]!=FEATURE_VERSION{return None;}
    let p=&structure["pattern"];
    let roles=p["roles"].as_array()?;
    // Frozen v1/v2 and sender-isolated v3 are separate exact-key namespaces.
    // Do not regenerate old snapshots or merge their denominators.
    (matches!(p["version"].as_u64(),Some(1|2|3))&&!roles.is_empty()&&roles.len()<=4096
        &&roles.iter().all(|r|r.as_u64().is_some_and(|v|v>0&&v<=31))).then_some(p)
}
fn span_start(o:&Value)->Option<u64>{o["source"]["start"].as_u64()}
// A correction is a verified change at an original source occurrence,
// not a reparse of a final recipient row. Missing or conflicting core
// slots split the view; never concatenate the surviving roles across them.
#[derive(Clone,Copy)]
struct VerifiedRoleSlot{
    start:usize,end:usize,paragraph:usize,before:u16,after:u16,
    corrected:bool,client_verified:bool,
}
fn corrected_repeat_region(groups:&mut BTreeMap<String,FieldCounts>,p:&Value,
    region:&[VerifiedRoleSlot],frozen:&Value,client:Option<&str>,
    covered:&mut Vec<(usize,usize)>){
    if !region.iter().any(|s|s.corrected){return;}
    let build=|after:bool|region.iter().map(|s|(s.start,s.end,s.paragraph,
        if after{s.after}else{s.before})).collect::<Vec<_>>();
    let before=super::features::verified_learning_repeats(&build(false));
    let after=super::features::verified_learning_repeats(&build(true));
    let shape=|r:&super::features::Repeat|json!([r.period,r.cycles,r.remainder]).to_string();
    let signature=|r:&super::features::Repeat|(r.span.start,r.span.end,r.period,r.cycles,r.remainder);
    let overlaps=|r:&super::features::Repeat,s:&VerifiedRoleSlot|r.span.start<s.end&&s.start<r.span.end;
    let affected=|r:&super::features::Repeat|region.iter().any(|s|s.corrected&&overlaps(r,s));
    // Only contradict an independently reconstructed frozen repeat. A
    // newly exposed subrun is not evidence that the old engine asserted it.
    let old_frozen=|r:&super::features::Repeat|rows(frozen).any(|v|
        v["start"].as_u64()==Some(r.span.start as u64)&&v["end"].as_u64()==Some(r.span.end as u64)&&
        v["period"].as_u64()==Some(r.period as u64)&&v["cycles"].as_u64()==Some(r.cycles as u64)&&
        v["remainder"].as_u64()==Some(r.remainder as u64));
    let mut removed=before.iter().filter(|r|affected(r)&&old_frozen(r)&&
        !after.iter().any(|a|signature(a)==signature(r))).collect::<Vec<_>>();
    let mut added=after.iter().filter(|r|affected(r)&&
        !before.iter().any(|b|signature(b)==signature(r))).collect::<Vec<_>>();
    // Shape is the existing repeat feature, not a role-label key. Do not
    // cast opposite votes for an unchanged shape merely moved in a region.
    let mut i=0;
    while i<removed.len(){
        if let Some(j)=added.iter().position(|r|shape(r)==shape(removed[i])){
            removed.remove(i);added.remove(j);
        }else{i+=1;}
    }
    if removed.is_empty()&&added.is_empty(){return;}
    let scoped=client.filter(|_|region.iter().all(|s|s.client_verified));
    for scoped in std::iter::once(None).chain(scoped.into_iter().map(Some)){
        let key=json!({"pattern":p,"task":"repeat","feature":Value::Null,"client":scoped}).to_string();
        let count=groups.entry(key).or_default();
        // Each changed run contributes one verified structural fact.
        // There is no synthetic "no repeat" positive/negative candidate.
        for r in &removed{
            *count.negative.entry(shape(r)).or_default()+=1;
            count.observations+=1;count.explicit_corrections+=1;
        }
        for r in &added{
            *count.positive.entry(shape(r)).or_default()+=1;
            count.observations+=1;count.explicit_corrections+=1;
        }
    }
    // The same source run cannot also vote as an unchanged frozen repeat.
    covered.extend(added.iter().map(|r|(r.span.start,r.span.end)));
}
fn corrected_repeat_groups(groups:&mut BTreeMap<String,FieldCounts>,p:&Value,structure:&Value,
    types:&[&Value],client:Option<&str>)->Vec<(usize,usize)>{
    if !types.iter().any(|o|eligible(o)&&o["outcome"]=="explicit_correction_observed"){return Vec::new();}
    let Some(slots)=structure["slots"].as_array()else{return Vec::new();};
    // Older snapshots without the full lexical role mask retain their
    // existing frozen observations, but cannot prove a corrected view.
    let positions=slots.iter().map(|s|Some((
        usize::try_from(s["start"].as_u64()?).ok()?,
        usize::try_from(s["paragraph"].as_u64()?).ok()?,
        u16::try_from(s["roles"].as_u64()?).ok()?
    ))).collect::<Option<Vec<_>>>();
    let Some(positions)=positions else{return Vec::new();};
    if !positions.windows(2).all(|w|w[0].0<w[1].0&&w[0].1<=w[1].1){return Vec::new();}
    let mut by_start=BTreeMap::<usize,Vec<&Value>>::new();
    for &o in types{
        let Some(start)=span_start(o).and_then(|s|usize::try_from(s).ok())else{return Vec::new();};
        if positions.binary_search_by_key(&start,|s|s.0).is_err(){
            // A correction outside the frozen source view cannot prove
            // that no intervening structural role was omitted.
            return Vec::new();
        }
        by_start.entry(start).or_default().push(o);
    }
    let mut region=Vec::<VerifiedRoleSlot>::new();
    let mut covered=Vec::new();
    let mut blocked_until=0;
    for (i,&(start,paragraph,mask)) in positions.iter().enumerate(){
        let observations=by_start.get(&start).map(Vec::as_slice).unwrap_or(&[]);
        let structural=mask&31!=0||observations.iter().any(|o|
            ["initialCandidates","finalCandidates"].iter().any(|key|
                rows(&o[*key]).any(|v|v.as_str().is_some_and(|k|super::features::learning_role(k)!=0))));
        if !structural{continue;}
        let slot=(||{
            let [o]=observations else{return None;};
            if !eligible(o)||start<blocked_until{return None;}
            let old=one(o,"initialCandidates")?;
            let new=one(o,"finalCandidates")?;
            let before=super::features::learning_role(old);
            let after=super::features::learning_role(new);
            let corrected=o["outcome"]=="explicit_correction_observed";
            if (before==0&&old!="note")||(after==0&&new!="note")||
                mask&31!=before||(before==0&&mask&32==0){return None;}
            if corrected{
                if old==new||one(o,"negativeCandidates")!=Some(old)||one(o,"positiveCandidates")!=Some(new){return None;}
            }else if old!=new{return None;}
            let end=usize::try_from(o["source"]["end"].as_u64()?).ok()?;
            if end<=start||positions.get(i+1).is_some_and(|next|end>next.0){return None;}
            Some(VerifiedRoleSlot{start,end,paragraph,before,after,corrected,
                client_verified:!corrected||(o["auditClientId"].as_str()==client&&
                    o["auditClientSelection"]=="MANUAL")})
        })();
        if let Some(slot)=slot{
            region.push(slot);
        }else{
            corrected_repeat_region(groups,p,&region,&structure["repeats"],client,&mut covered);
            region.clear();
            // An overlapping unresolved field is a barrier until its
            // original extent ends, not just at its first coordinate.
            for o in observations{
                if let Some(end)=o["source"]["end"].as_u64().and_then(|v|usize::try_from(v).ok()){
                    blocked_until=blocked_until.max(end);
                }
            }
            for s in rows(&structure["structuralSlots"]){
                if s["start"].as_u64()==Some(start as u64){
                    if let Some(end)=s["end"].as_u64().and_then(|v|usize::try_from(v).ok()){
                        blocked_until=blocked_until.max(end);
                    }
                }
            }
        }
    }
    corrected_repeat_region(groups,p,&region,&structure["repeats"],client,&mut covered);
    covered
}

fn structural_groups(groups:&mut BTreeMap<String,FieldCounts>,p:&Value,structure:&Value,
    compared:&Value,client:Option<&str>){
    let mut slots=BTreeMap::new();
    for slot in rows(&structure["slots"]){
        if let (Some(start),Some(line),Some(scalar),Some(paragraph))=(slot["start"].as_u64(),
            slot["line"].as_i64(),slot["scalar"].as_i64(),slot["paragraph"].as_i64()){
            slots.insert(start,(line,scalar,paragraph));
        }
    }
    let mut types=rows(&compared["observations"]).filter(|o|o["task"]=="type")
        .collect::<Vec<_>>();
    types.sort_by_key(|o|span_start(o).unwrap_or(u64::MAX));
    let explicit=|o:&Value|o["outcome"]=="explicit_correction_observed";
    let client_for=|o:&Value|client.filter(|id|!explicit(o)||
        (o["auditClientId"].as_str()==Some(*id)&&o["auditClientSelection"]=="MANUAL"));
    if !types.is_empty()&&types.iter().all(|o|eligible(o)&&one(o,"initialCandidates").is_some()
        &&one(o,"finalCandidates").is_some()&&span_start(o).is_some_and(|s|slots.contains_key(&s))){
        let initial=types.iter().filter_map(|o|one(o,"initialCandidates")).collect::<Vec<_>>();
        let final_order=types.iter().filter_map(|o|one(o,"finalCandidates")).collect::<Vec<_>>();
        if let Some(o)=evidence(json!(initial),json!(final_order),types.iter().any(|o|explicit(o))){
            let scoped=client.filter(|_|types.iter().all(|o|client_for(o).is_some()));
            add(groups,p,"whole_order",&Value::Null,&o,scoped);
        }
    }
    let corrected_coverage=corrected_repeat_groups(groups,p,structure,&types,client);
    // Revalidate only the core tokens that constitute each frozen run.
    // A correction elsewhere is irrelevant; incomplete/ambiguous local
    // evidence never becomes a positive repeat observation.
    let structural=structure["structuralSlots"].as_array()
        .or_else(||structure["slots"].as_array());
    if let Some(structural)=structural{
        let by_start=types.iter().filter_map(|o|span_start(o).map(|s|(s,*o)))
            .fold(BTreeMap::<u64,Vec<&Value>>::new(),|mut m,(s,o)|{m.entry(s).or_default().push(o);m});
        for r in rows(&structure["repeats"]){
            let (Some(start),Some(end),Some(period),Some(cycles),Some(remainder))=
                (r["start"].as_u64(),r["end"].as_u64(),r["period"].as_u64(),
                 r["cycles"].as_u64(),r["remainder"].as_u64())else{continue;};
            if start>=end||period==0||cycles<2||remainder>=period{continue;}
            if corrected_coverage.iter().any(|&(a,b)|(a as u64)<end&&start<(b as u64)){continue;}
            let Some(expected)=period.checked_mul(cycles).and_then(|v|v.checked_add(remainder))else{continue;};
            let tokens=structural.iter().filter(|s|s["start"].as_u64().is_some_and(|p|start<=p&&p<end)
                &&s["roles"].as_u64().is_some_and(|v|v&31!=0)).collect::<Vec<_>>();
            if tokens.len() as u64!=expected{continue;}
            let verified=tokens.iter().all(|s|{
                let role=s["roles"].as_u64().unwrap_or(0)&31;
                let Some(obs)=s["start"].as_u64().and_then(|p|by_start.get(&p))else{return false;};
                // Require every bit in the frozen token to have a unique
                // unchanged, eligible type observation at the same start.
                let mut observed=0u64;
                for o in obs{
                    let Some(kind)=one(o,"finalCandidates")else{return false;};
                    let bit=u64::from(super::features::learning_role(kind));
                    if bit==0{continue;}
                    if !eligible(o)||explicit(o)||one(o,"initialCandidates")!=Some(kind)
                        ||observed&bit!=0{return false;}
                    observed|=bit;
                }
                observed==role
            });
            if !verified{continue;}
            let v=json!([period,cycles,remainder]);
            if let Some(o)=evidence(v.clone(),v,false){add(groups,p,"repeat",&Value::Null,&o,client);}
        }
    }
    // The most recent verified occurrence of each role is sufficient to
    // record partial order and exact signed distance distributions without
    // materializing all pairs. An unresolved same-role observation breaks
    // that role's chain rather than becoming a weak vote.
    let mut last=BTreeMap::<String,&Value>::new();
    for o in types{
        let Some(role)=one(o,"finalCandidates")else{last.clear();continue;};
        let Some(start)=span_start(o)else{last.clear();continue;};
        let Some(&target)=slots.get(&start)else{last.clear();continue;};
        if !eligible(o){last.remove(role);continue;}
        for prior in last.values(){
            let Some(&origin)=span_start(prior).and_then(|s|slots.get(&s))else{continue;};
            let old=json!([one(prior,"initialCandidates"),one(o,"initialCandidates")]);
            let new=json!([one(prior,"finalCandidates"),role]);
            let corrected=explicit(prior)||explicit(o);
            let scoped=client.filter(|_|client_for(prior).is_some()&&client_for(o).is_some());
            if let Some(pair)=evidence(old.clone(),new.clone(),corrected){
                add(groups,p,"partial_order",&Value::Null,&pair,scoped);
            }
            for (metric,distance) in [("line_distance",target.0-origin.0),
                ("character_distance",target.1-origin.1),("paragraph_distance",target.2-origin.2)]{
                let old_value=json!([old,distance]);
                let new_value=json!([new,distance]);
                if let Some(fact)=evidence(old_value,new_value,corrected){
                    add(groups,p,metric,&Value::Null,&fact,scoped);
                }
            }
        }
        last.insert(role.to_owned(),o);
    }
}
fn contribution(order:&Value)->Result<Option<(BTreeMap<String,FieldCounts>,String)>,String>{
    let confirmed=order["confirmedAt"].as_str().filter(|v|!v.trim().is_empty());
    let snapshot=&order["confirmationSnapshot"];
    if order["learningActive"]!=true||confirmed.is_none()||snapshot["at"].as_str()!=confirmed
        ||order["deletedAt"].as_str().is_some_and(|v|!v.trim().is_empty()){return Ok(None);}
    let structure=&snapshot["recognitionBaseline"]["initialAnalysis"]["documentStructure"];
    let Some(p)=pattern(structure)else{return Ok(None);};
    let compared=super::observations::compare(order)?;
    let coverage=compared["auditCoverage"].as_str().unwrap_or("unavailable").to_owned();
    let mut groups=BTreeMap::new();
    if compared["status"]!="compared"||coverage!="verified_manifest"{return Ok(Some((groups,coverage)));}
    let client=client_context(order,&compared);
    for o in rows(&compared["observations"]){
        let Some(task)=o["task"].as_str().filter(|t|matches!(*t,"type"|"product"|"variant"|"quantity"|"recipient_ownership"|"product_ownership"|"quantity_link"))else{continue;};
        let mut scoped=client.as_deref();
        if o["outcome"]=="explicit_correction_observed"&&
            (o["auditClientId"].as_str()!=scoped||o["auditClientSelection"]!="MANUAL"){scoped=None;}
        let feature=if task=="recipient_ownership"||task=="product_ownership"||task=="quantity_link"{
            json!({"sourceKind":o["sourceKind"]})
        }else{Value::Null};
        add(&mut groups,p,task,&feature,o,scoped);
    }
    structural_groups(&mut groups,p,structure,&compared,client.as_deref());
    Ok(Some((groups,coverage)))
}
pub(super) fn statistics(payload:&Value)->Result<Value,String>{
    let orders=payload["orders"].as_array().ok_or("확정 주문 목록이 없습니다.")?;
    // This is a bounded explicit batch, not a latest-250 training cohort.
    if orders.len()>250{return Err("한 번에 최대 250개 주문을 집계합니다.".into());}
    let mut seen=BTreeMap::<&str,&Value>::new();
    let mut groups=BTreeMap::<String,FieldCounts>::new();
    let mut verified=0;let mut unavailable=0;let mut incomplete=0;
    let mut without_context=0;
    for order in orders{
        let id=order["id"].as_str().filter(|s|!s.is_empty()).ok_or("확정 주문 ID 누락")?;
        if let Some(old)=seen.get(id){
            if *old!=order{return Err("동일 주문의 상충된 확정 자료입니다.".into());}
            continue;
        }
        seen.insert(id,order);
        match contribution(order)?{
            Some((local,coverage)) if coverage=="verified_manifest"=>{
                verified+=1;
                if local.is_empty(){without_context+=1;}
                for (key,count) in local{groups.entry(key).or_default().add_order(count);}
            }
            Some(_)=>incomplete+=1,
            None=>unavailable+=1,
        }
    }
    Ok(json!({"featureVersion":FEATURE_VERSION,"status":"diagnostic_only","eligibleForDurableLearning":false,
        "uniqueOrders":seen.len(),"unavailableOrders":unavailable,"ordersWithoutMatchingContext":without_context,
        "auditCoverage":{"verifiedManifestOrders":verified,"legacyUnverifiedOrders":0,"incompleteHistoryOrders":incomplete},
        "statistics":[],"fieldStatistics":[],
        "fieldContextStatistics":groups.into_iter().map(|(key,count)|json!({"key":key,"counts":count.wire()})).collect::<Vec<_>>()
    }))
}
pub(super) fn summarize_confirmation(order:&Value)->Result<Value,String>{
    statistics(&json!({"orders":[order]}))
}
#[cfg(test)]
mod tests{
    use super::*;
    fn fixture(id:&str,roles:&[u16])->Value{
        let source=json!({"start":0,"end":1,"text":"가","field":"name","targetId":"r","recipientId":"r"});
        let row=json!({"id":"r","name":"가","sources":[source],"items":[]});
        let first=json!({"recipients":[row],"candidates":[{"start":0,"end":1,"text":"가","kind":"name","value":"가"}],
            "documentStructure":{"schemaVersion":2,"pattern":{"version":1,"roles":roles},
                "slots":[{"start":0,"line":0,"paragraph":0,"scalar":0}],"repeats":[]}});
        json!({"id":id,"learningActive":true,"confirmedAt":"2026-01-01T00:00:00Z","recognitionAuditEvents":[],
            "confirmationSnapshot":{"at":"2026-01-01T00:00:00Z","raw":"가","recipients":[row],
                "recognitionBaseline":{"schemaVersion":1,"auditEventIds":[],"initialAnalysis":first}}})
    }
    #[test]
    fn repeat_uses_only_verified_local_tokens(){
        let structure=json!({"slots":[{"start":0,"line":0,"scalar":0,"paragraph":0},
            {"start":2,"line":0,"scalar":2,"paragraph":0},{"start":4,"line":1,"scalar":4,"paragraph":0},
            {"start":6,"line":1,"scalar":6,"paragraph":0},{"start":8,"line":2,"scalar":8,"paragraph":0}],
            "structuralSlots":[{"start":0,"roles":1},{"start":2,"roles":8},
                {"start":4,"roles":1},{"start":6,"roles":8},{"start":8,"roles":4}],
            "repeats":[{"start":0,"end":8,"period":2,"cycles":2,"remainder":0}]});
        let obs=|start:u64,kind:&str,valid:bool|json!({"source":{"start":start},"task":"type",
            "initialCandidates":[kind],"finalCandidates":[kind],"eligibleForCandidateLearning":valid,
            "outcome":if valid{"unchanged_observed"}else{"changed_requires_review"}});
        let mut compared=json!({"observations":[obs(0,"name",true),obs(2,"product",true),
            obs(4,"name",true),obs(6,"product",true),obs(8,"address",false)]});
        let p=json!({"version":1,"roles":[1,8,4]});
        let mut groups=BTreeMap::new();
        structural_groups(&mut groups,&p,&structure,&compared,None);
        let repeat=|groups:&BTreeMap<String,FieldCounts>|groups.iter().any(|(k,v)|
            serde_json::from_str::<Value>(k).unwrap()["task"]=="repeat"&&v.weak.values().sum::<u64>()==1);
        assert!(repeat(&groups));
        compared["observations"][1]=obs(2,"product",false);
        groups.clear();
        structural_groups(&mut groups,&p,&structure,&compared,None);
        assert!(!repeat(&groups));
    }
    #[test]
    fn verified_correction_can_create_or_remove_repeat_without_weak_duplicate(){
        let p=json!({"version":3,"roles":[1,8,4,8]});
        let case=|old:&[&str],new:&[&str],unresolved:Option<usize>,frozen:bool|{
            let slots=old.iter().enumerate().map(|(i,k)|json!({"start":2*i,"line":i,"scalar":2*i,
                "paragraph":0,"roles":super::super::features::learning_role(k)})).collect::<Vec<_>>();
            let structural=old.iter().enumerate().map(|(i,k)|json!({"start":2*i,"end":2*i+1,
                "roles":super::super::features::learning_role(k)})).collect::<Vec<_>>();
            let obs=old.iter().zip(new).enumerate().map(|(i,(&a,&b))|{
                let mut o=json!({"source":{"start":2*i,"end":2*i+1},"task":"type",
                    "initialCandidates":[a],"finalCandidates":[b],
                    "eligibleForCandidateLearning":unresolved!=Some(i),
                    "outcome":if unresolved==Some(i){"changed_requires_review"}else if a!=b{
                        "explicit_correction_observed"}else{"unchanged_observed"}});
                if a!=b{o["negativeCandidates"]=json!([a]);o["positiveCandidates"]=json!([b]);}
                o
            }).collect::<Vec<_>>();
            let repeats=if frozen{json!([{"start":0,"end":7,"period":2,"cycles":2,"remainder":0}])}
                else{json!([])};
            let structure=json!({"slots":slots,"structuralSlots":structural,"repeats":repeats});
            let mut groups=BTreeMap::new();
            structural_groups(&mut groups,&p,&structure,&json!({"observations":obs}),None);
            groups.into_iter().find(|(k,_)|serde_json::from_str::<Value>(k).unwrap()["task"]=="repeat")
                .map(|(_,v)|v)
        };
        let repeated=["name","product","name","product"];
        let irregular=["name","product","address","product"];
        let created=case(&irregular,&repeated,None,false).unwrap();
        assert_eq!(created.positive.get("[2,2,0]"),Some(&1));
        assert!(created.negative.is_empty()&&created.weak.is_empty());
        assert_eq!(created.explicit_corrections,1);
        let removed=case(&repeated,&irregular,None,true).unwrap();
        assert_eq!(removed.negative.get("[2,2,0]"),Some(&1));
        assert!(removed.positive.is_empty()&&removed.weak.is_empty());
        let mut total=FieldCounts::default();total.add_order(removed);
        assert_eq!(total.wire()["explicitCorrectionOrders"],1);
        assert_eq!(total.wire()["explicitCorrectionCount"],1);
        assert!(case(&irregular,&repeated,Some(1),false).is_none());
        assert!(case(&irregular,&repeated,Some(2),false).is_none());
        let unchanged=case(&repeated,&repeated,None,true).unwrap();
        assert_eq!(unchanged.weak.get("[2,2,0]"),Some(&1));
        assert!(unchanged.positive.is_empty()&&unchanged.negative.is_empty());
        // The core detector folds optional same-paragraph product counts
        // in both views, so count slots cannot create a second repeat.
        let with_counts=["name","product","quantity","address","product","quantity"];
        let corrected_counts=["name","product","quantity","name","product","quantity"];
        let counts=case(&with_counts,&corrected_counts,None,false).unwrap();
        assert_eq!(counts.positive.get("[2,2,0]"),Some(&1));
    }
    #[test]
    fn pattern_b_is_invariant_under_pattern_a_growth(){
        let b=fixture("b",&[1,2,4]);let a=fixture("a",&[1,4,2]);
        let base=statistics(&json!({"orders":[b]})).unwrap();
        let all=statistics(&json!({"orders":[b,a,fixture("a2",&[1,4,2]),a]})).unwrap();
        let select=|report:&Value|rows(&report["fieldContextStatistics"]).filter(|r|
            serde_json::from_str::<Value>(r["key"].as_str().unwrap()).unwrap()["pattern"]["roles"]==json!([1,2,4]))
            .cloned().collect::<Vec<_>>();
        assert!(!select(&base).is_empty());assert_eq!(select(&base),select(&all));
        assert_eq!(all["uniqueOrders"],3);
    }
    #[test]
    fn normalized_pattern_version_does_not_mix_frozen_legacy_keys(){
        let old=fixture("old",&[1,2,4]);
        let mut new=fixture("new",&[1,2,4]);
        new["confirmationSnapshot"]["recognitionBaseline"]["initialAnalysis"]
            ["documentStructure"]["pattern"]["version"]=json!(2);
        let report=statistics(&json!({"orders":[old,new]})).unwrap();
        let keys=rows(&report["fieldContextStatistics"]).map(|row|
            serde_json::from_str::<Value>(row["key"].as_str().unwrap()).unwrap())
            .collect::<Vec<_>>();
        assert!(keys.iter().any(|k|k["pattern"]["version"]==1));
        assert!(keys.iter().any(|k|k["pattern"]["version"]==2));
        assert!(rows(&report["fieldContextStatistics"]).all(|r|r["counts"]["independentOrders"]==1));
    }
    #[test]
    fn confirmed_and_corrected_learning_contributions_are_retractable(){
        let mut order=fixture("a",&[1]);
        let report=summarize_confirmation(&order).unwrap();
        assert!(rows(&report["fieldContextStatistics"]).any(|r|r["counts"]["weakUnchangedCount"]==1));
        order["learningActive"]=json!(false);
        assert!(rows(&summarize_confirmation(&order).unwrap()["fieldContextStatistics"]).next().is_none());
        order["learningActive"]=json!(true);
        order["confirmationSnapshot"]["recognitionBaseline"]["auditEventIds"]=json!(["missing"]);
        assert!(rows(&summarize_confirmation(&order).unwrap()["fieldContextStatistics"]).next().is_none());
        let mut c=FieldCounts::default();
        c.add_observation(&json!({"outcome":"explicit_correction_observed","eligibleForCandidateLearning":true,
            "negativeCandidates":["address"],"positiveCandidates":["name"]}));
        assert_eq!(c.wire()["explicitNegativeCandidates"]["address"],1);
        assert_eq!(c.wire()["explicitPositiveCandidates"]["name"],1);
        assert_eq!(c.wire()["weakUnchangedCount"],0);
    }
}
