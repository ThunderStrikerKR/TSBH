//! Selected-client evidence for the existing sender/recipient zone decision.
//! No address rewriting, new candidate classifier, or fuzzy client selection.
use serde_json::{json,Value};
use regex::Regex;
use std::sync::OnceLock;
use super::{SelectedRecord,SourceGeometry,SourceZone,DocumentSpan,weights};
pub(super) fn isolated_ranges(rows:&[SelectedRecord<'_,'_>])->Vec<DocumentSpan>{
    let mut ranges=rows.iter().filter(|r|!r.unresolved&&r.zone==SourceZone::Sender)
        .map(|r|DocumentSpan{start:r.row.line.start,end:r.row.line.start+r.row.line.text.len()})
        .collect::<Vec<_>>();
    ranges.sort_unstable();
    // Selected records are disjoint; merge any overlap defensively for
    // the feature index without changing the underlying lexical candidates.
    let mut out:Vec<DocumentSpan>=Vec::new();
    for s in ranges{
        if let Some(last)=out.last_mut(){
            if s.start<=last.end{last.end=last.end.max(s.end);continue;}
        }
        out.push(s);
    }
    out
}
fn similarity(edits:usize,len:usize)->i64{
    if len==0{0}else{weights::SCALE-weights::ratio(edits,len)}
}
fn text<'a>(v:&'a Value,k:&str)->&'a str{v[k].as_str().unwrap_or("")}
fn compact(s:&str)->String{
    s.chars().filter(|c|c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}
fn digits(s:&str)->String{s.chars().filter(char::is_ascii_digit).collect()}
fn distance(a:&str,b:&str)->usize{
    let b=b.chars().collect::<Vec<_>>();
    let mut row=(0..=b.len()).collect::<Vec<_>>();
    for (i,c) in a.chars().enumerate(){
        let mut prev=row[0];row[0]=i+1;
        for (j,&d) in b.iter().enumerate(){
            let old=row[j+1];
            row[j+1]=(row[j]+1).min(old+1).min(prev+usize::from(c!=d));
            prev=old;
        }
    }
    row[b.len()]
}
fn admin(s:&str)->String{
    let s=match s{
        "서울특별시"|"서울시"=>"서울","부산광역시"|"부산시"=>"부산",
        "대구광역시"|"대구시"=>"대구","인천광역시"|"인천시"=>"인천",
        "광주광역시"|"광주시"=>"광주","대전광역시"|"대전시"=>"대전",
        "울산광역시"|"울산시"=>"울산","세종특별자치시"|"세종시"=>"세종",
        "경기도"=>"경기","강원특별자치도"|"강원도"=>"강원",
        "전북특별자치도"|"전라북도"=>"전북","전라남도"=>"전남",
        "충청북도"=>"충북","충청남도"=>"충남","경상북도"=>"경북","경상남도"=>"경남",
        "제주특별자치도"|"제주도"=>"제주",other=>other
    };
    let s=compact(s);
    if s.chars().count()>2&&s.ends_with(['구','군','시']){
        s[..s.char_indices().last().unwrap().0].to_owned()
    }else{s}
}
#[derive(Debug)]
struct Address{admin:Vec<String>,street:String,number:String,detail:String}
fn address_parts(s:&str)->Option<Address>{
    static RE:OnceLock<Regex>=OnceLock::new();
    let re=RE.get_or_init(||Regex::new(r"(?P<street>[가-힣A-Za-z][가-힣A-Za-z0-9·.\-]*?[가-힣])\s*(?P<number>[0-9]+(?:-[0-9]+)?)(?:$|[\s,(])").unwrap());
    let s=super::address_relation::normalize(s);
    let c=re.captures(&s)?;
    let m=c.get(0)?;
    let prefix=s[..m.start()].trim().trim_start_matches("주소:").trim_start_matches("주소：");
    Some(Address{admin:prefix.split_whitespace().map(admin).filter(|v|!v.is_empty()).collect(),
        street:compact(c.name("street")?.as_str()),number:c.name("number")?.as_str().to_owned(),
        detail:compact(&s[m.end()..])})
}
fn compatible_admin(a:&[String],b:&[String])->bool{
    // Missing administrative prefixes are not contradictions.
    a.is_empty()||b.is_empty()||a.ends_with(b)||b.ends_with(a)
}
fn address_evidence(a:&str,b:&str)->Value{
    if a.trim().is_empty()||b.trim().is_empty()||a.chars().count()>512||b.chars().count()>512{return Value::Null;}
    let normalized=compact(a)==compact(b);
    let (Some(a),Some(b))=(address_parts(a),address_parts(b))else{
        return json!({"normalizedExact":normalized,"parsed":false,"corroboratedCore":false});
    };
    let administrative=compatible_admin(&a.admin,&b.admin);
    let street_edits=distance(&a.street,&b.street);
    let building=a.number==b.number;
    let street_similarity=similarity(street_edits,a.street.chars().count().max(b.street.chars().count()));
    let detail=if a.detail.is_empty()||b.detail.is_empty(){"missing"}
        else if a.detail==b.detail{"same"}else{"different"};
    // A single road-character edit is evidence, never a corrected address.
    // Different numeric identifiers or explicit detail contradictions do
    // not qualify as the narrow corroborated sender hypothesis.
    let core=administrative&&building&&street_edits<=1&&
        (street_edits==0||a.street.chars().count()>=3&&b.street.chars().count()>=3)&&detail!="different";
    json!({"parsed":true,"normalizedExact":normalized,"administrativeCompatible":administrative,
        "streetEdits":street_edits,"streetSimilarity":street_similarity,
        "buildingNumberExact":building,"detail":detail,
        "similarity":if core{street_similarity}else{0},"corroboratedCore":core})
}
fn best_name(value:&str,client:&Value)->Option<(bool,usize,i64)>{
    let a=compact(value);
    if a.chars().count()<2||a.chars().count()>100{return None;}
    std::iter::once(text(client,"name")).chain(["shortNames","identifiers"].into_iter().flat_map(|k|
        text(client,k).split(|c|matches!(c,','|';'|'|'|'\n'))))
        .map(compact).filter(|b|b.chars().count()>=2&&b.chars().count()<=100)
        .map(|b|{let d=distance(&a,&b);
            (a==b,d,similarity(d,a.chars().count().max(b.chars().count())))})
        .min_by_key(|&(_,d,score)|(d,-score))
}
pub(super) fn evaluate(state:&Value,client:Option<&Value>,rows:&[SelectedRecord<'_,'_>],
    geometry:&SourceGeometry<'_>,profile:weights::Profile)->Option<Value>{
    let ctx=client?;
    let id=ctx["id"].as_str().filter(|s|!s.is_empty())?;
    let mode=ctx["orderType"].as_str().filter(|m|matches!(*m,"AGENCY"|"DEALER"))?;
    let mut found=state["clients"].as_array()?.iter().filter(|c|
        c["id"].as_str()==Some(id)&&c["active"]!=false&&
        (c["deletedAt"].is_null()||c["deletedAt"].as_str()==Some("")));
    let client=found.next()?;
    if found.next().is_some(){return None;}
    let mut evidence=Vec::new();
    for (i,selection) in rows.iter().enumerate(){
        let row=selection.row;
        let line=&row.line;
        let raw=line.text.trim();
        let name_source=raw.split_once([':', '：']).filter(|(prefix,_)|
            matches!(prefix.trim(),"송하인"|"송하인명"|"보내는 분"|"보내는 사람"|"상호"|"이름"))
            .map_or(raw,|(_,v)|v.trim());
        let name=best_name(name_source,client);
        // Whole-line comparison is only corroboration when it matches the
        // full dealer name/tag, not when a short tag is a substring.
        let name_exact=name.is_some_and(|(exact,_,_)|exact);
        let mut addresses=row.address_candidates.iter().map(|c|
            address_evidence(&c.value,text(client,"address"))).filter(|v|!v.is_null()).collect::<Vec<_>>();
        // A malformed road suffix can escape the lexical address detector.
        // Compare the bounded record as evidence, never synthesize a field.
        if addresses.is_empty()&&row.contacts.is_empty()&&!row.ignored&&row.note.is_none(){
            let v=address_evidence(raw,text(client,"address"));
            if v["parsed"]==true{addresses.push(v);}
        }
        let addr=addresses.iter().any(|v|v["corroboratedCore"]==true);
        let phones=[digits(text(client,"phone")),digits(text(client,"mobile"))];
        let contacts=row.contacts.iter().map(|c|{
            let written=digits(&c.value);
            let best=phones.iter().filter(|p|p.len()>=9&&p.len()<=11)
                .map(|p|{let d=distance(&written,p);(d,similarity(d,written.len().max(p.len())))})
                .min_by_key(|&(d,s)|(d,-s));
            json!({"exact":best.is_some_and(|(d,_)|d==0),"digitEdits":best.map(|(d,_)|d),
                "similarity":best.map_or(0,|(_,s)|s)})
        }).collect::<Vec<_>>();
        let contact_exact=contacts.len()==1&&contacts[0]["exact"]==true;
        // Narrow first integration: a whole record must be accounted for.
        // A shared line with unrelated data must remain in competition.
        let contact_only=row.contacts.len()==1&&{
            let c=&row.contacts[0];
            let before=line.text[..c.span.0].trim();
            let after=line.text[c.span.1..].trim();
            after.is_empty()&&(before.is_empty()||matches!(before.trim_end_matches([':', '：']).trim(),
                "연락처"|"전화"|"전화번호"|"휴대전화"|"휴대폰"|"TEL"))
        };
        let address_only=addr&&row.address_candidates.iter().any(|c|
            line.text[..c.span.0].trim().trim_end_matches([':', '：']).trim().is_empty()
            &&line.text[c.span.1..].trim().is_empty())&&row.contacts.is_empty();
        let fallback_address_only=addr&&row.address_candidates.is_empty()&&row.contacts.is_empty()
            &&address_parts(raw).is_some_and(|a|a.detail.is_empty())&&
            row.quantities.is_empty();
        let eligible=!selection.unresolved&&selection.zone==SourceZone::Unspecified&&
            !row.ignored&&row.note.is_none()&&!row.dispatch&&
            (name_exact||contact_exact&&contact_only||address_only||fallback_address_only);
        let scores=[name.map_or(0,|(_,_,s)|s),
            addresses.iter().filter_map(|v|v["similarity"].as_i64()).max().unwrap_or(0),
            contacts.iter().filter_map(|v|v["similarity"].as_i64()).max().unwrap_or(0)];
        if name_exact||!addresses.is_empty()||!contacts.is_empty()||name.is_some_and(|(_,d,_)|d<=1){
            evidence.push(json!({"record":i,"start":geometry.utf16(line.start),
                "end":geometry.utf16(line.start+line.text.len()),
                "zone":match selection.zone{SourceZone::Sender=>"sender",SourceZone::Recipient=>"recipient",
                    SourceZone::Common=>"common",SourceZone::Unspecified=>"unspecified"},
                "nameExact":name_exact,"nameEdits":name.map(|(_,d,_)|d),
                "similarityFeatures":scores,"weightedEvidence":profile.dealer_match_score(scores),
                "addresses":addresses,"contactMatches":contacts,"addressCore":addr,
                "contactExact":contact_exact,"wholeRecordMatch":eligible,
                "direction":if mode=="AGENCY"{"sender"}else{"recipient"}}));
        }
    }
    Some(json!({"schemaVersion":1,"orderType":mode,"clientId":id,"records":evidence,
        "hypothesisApplied":false,"isolatedSpans":[],
        "evidenceWeights":profile.dealer_match,"weightProfile":profile.id}))
}
pub(super) fn bounded_sender_hypothesis(context:&Value,rows:&[SelectedRecord<'_,'_>])->Option<Vec<usize>>{
    if context["orderType"]!="AGENCY"{return None;}
    // Preserve explicit recipient labels. Only a contiguous dealer block
    // before a separately written recipient is eligible for this first
    // automatic comparison. No inference is made for unlabelled layouts
    // without independent destination evidence.
    let boundary=rows.iter().position(|r|!r.unresolved&&r.zone==SourceZone::Recipient)?;
    if boundary<2{return None;}
    let records=context["records"].as_array()?;
    let mut selected=Vec::new();
    let (mut name,mut address,mut contact)=(false,false,false);
    let mut score_by_role=[0i64;3];
    for i in (0..boundary).rev(){
        let Some(e)=records.iter().find(|e|e["record"].as_u64()==Some(i as u64))else{break;};
        if e["wholeRecordMatch"]!=true{break;}
        name|=e["nameExact"]==true;address|=e["addressCore"]==true;
        contact|=e["contactExact"]==true;
        // Independent roles are counted once even if a dealer repeats a
        // phone or address. Only the already corroborated roles vote here.
        for (j,confirmed) in [e["nameExact"]==true,e["addressCore"]==true,e["contactExact"]==true].into_iter().enumerate(){
            if confirmed{
                let feature=e["similarityFeatures"][j].as_i64().unwrap_or(0);
                let weight=context["evidenceWeights"][j].as_i64().unwrap_or(0);
                score_by_role[j]=score_by_role[j].max(feature*weight);
            }
        }
        selected.push(i);
    }
    (selected.len()>=2&&name&&address&&contact&&score_by_role.iter().sum::<i64>()>0).then_some(selected)
}
pub(super) fn preserves_other_sources(base:&Value,next:&Value,spans:&[(u64,u64)])->bool{
    let inside=|a:u64,b:u64|spans.iter().any(|&(x,y)|x<=a&&b<=y);
    let old=super::boundary_relationships(base);
    let new=super::boundary_relationships(next);
    // Do not discard non-dealer relationships or an independently
    // identified recipient. A comparison with no destination is invalid.
    if !next["recipients"].as_array().is_some_and(|r|!r.is_empty()){return false;}
    if !old.iter().filter(|r|!inside(r.1,r.2)).all(|r|new.contains(r)){return false;}
    if new.iter().any(|r|inside(r.1,r.2)){return false;}
    // In particular never suppress a product or quantity source merely
    // because a dealer token resembles it.
    !base["candidates"].as_array().into_iter().flatten().any(|c|
        matches!(c["kind"].as_str(),Some("product"|"quantity"))&&
        c["start"].as_u64().zip(c["end"].as_u64()).is_some_and(|(a,b)|inside(a,b)))
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn address_evidence_distinguishes_typos_missing_and_conflicting_numbers(){
        let master="서울특별시 종로구 삼일대로 428 2층";
        for raw in ["서울시 종로구 삼일대로428 2층","서울 종로 삼일대루 428","종로구 삼일대로 428"]{
            assert_eq!(address_evidence(raw,master)["corroboratedCore"],true,"{raw}");
        }
        for raw in ["서울 중구 삼일대로 428","서울 종로구 삼일대로 426","서울 종로구 삼일대로 428 3층"]{
            assert_eq!(address_evidence(raw,master)["corroboratedCore"],false,"{raw}");
        }
    }
    #[test]
    fn selected_dealer_and_mode_control_direction_without_address_rewrite(){
        let state=json!({"products":[],"aliases":[],"clients":[
            {"id":"c","name":"가상악기사","address":"서울특별시 종로구 삼일대로 428",
             "phone":"02-123-4567","active":true}]});
        let raw="가상악기사\n서울시 종로구 삼일대루 428\n02-123-4567\n수취인: 김가상\n010-2345-6789";
        let run=|mode|super::super::execute("analyze_order",json!({"raw":raw,"state":state,
            "client":{"id":"c","orderType":mode}})).unwrap();
        let dealer=run("DEALER");
        assert_eq!(dealer["senderContext"]["hypothesisApplied"],false);
        assert!(dealer["senderContext"]["records"].as_array().unwrap().iter().all(|e|e["direction"]=="recipient"));
        let agency=run("AGENCY");
        assert!(agency["senderContext"]["records"].as_array().unwrap().iter().any(|e|e["addressCore"]==true));
        assert!(agency["senderContext"]["records"].as_array().unwrap().iter().all(|e|e["direction"]=="sender"));
    }
}
