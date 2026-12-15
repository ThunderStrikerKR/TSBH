//! Shared category assignment invariant. Legacy ancestor IDs describe a
//! path, not a second placement. An empty assignment remains permitted.
use serde_json::{json,Value};
use std::collections::{HashMap,HashSet,BTreeSet};

fn rows<'a>(state:&'a Value,key:&str)->&'a [Value]{
    state[key].as_array().map(Vec::as_slice).unwrap_or(&[])
}
fn field<'a>(value:&'a Value,key:&str)->&'a str{
    value[key].as_str().unwrap_or("")
}
pub const MAX_CATEGORY_DEPTH:usize=4;
use crate::rules::catalog_membership::LEGACY_GROUPS;

/// A registered business is the group authority. Legacy keys are explicit,
/// stable compatibility links, independent of account bindings.
pub fn business_catalog_key(row:&Value)->&str{
    row["legacyCatalogKey"].as_str().filter(|key|LEGACY_GROUPS.iter().any(|(id,_)|id==key))
        .unwrap_or_else(||field(row,"id"))
}
pub fn category_root_id(key:&str)->String{format!("catalog-root:{key}")}
/// Same legacy fallback as the existing product/deletion identity.
pub fn product_catalog_key(product:&Value)->&str{
    product["catalog"].as_str().unwrap_or_else(||{
        if rows(product,"variants").iter().any(|v|field(v,"source")=="DEMO"){"DEMO"}else{"BANDOSTAND"}
    })
}

/// Include historical roots only when the existing catalog actually refers to
/// them. A new empty database has no implicit Bando organizations.
pub fn catalog_roots(state:&Value)->Vec<Value>{
    let mut roots=Vec::new();
    let profiles=rows(&state["settings"],"businessProfiles");
    let cats=rows(state,"categories");
    let products=rows(state,"products");
    for (key,name) in LEGACY_GROUPS{
        let id=category_root_id(key);
        if cats.iter().any(|c|field(c,"id")==id||field(c,"parentId")==id)
            || products.iter().any(|p|product_catalog_key(p)==key||
                rows(p,"categories").iter().any(|v|v.as_str()==Some(id.as_str()))){
            roots.push(json!({"id":id,"name":name,"parentId":null}));
        }
    }
    for row in profiles{
        let key=business_catalog_key(row);
        if key.is_empty(){continue;}
        let id=category_root_id(key);
        let root=json!({"id":id,"name":row["name"],"parentId":null});
        if let Some(old)=roots.iter_mut().find(|r|r["id"]==root["id"]){*old=root;}
        else{roots.push(root);}
    }
    roots
}
pub fn catalog_categories(state:&Value)->Vec<Value>{
    let mut cats=rows(state,"categories").to_vec();
    for root in catalog_roots(state){
        if let Some(old)=cats.iter_mut().find(|c|c["id"]==root["id"]){
            old["name"]=root["name"].clone();
        }else{cats.push(root);}
    }
    cats
}
pub fn catalog_group_for_category(state:&Value,id:&str)->Option<String>{
    let profiles=rows(&state["settings"],"businessProfiles");
    let cats=rows(state,"categories");
    let mut cursor=id;
    let mut seen=HashSet::new();
    while !cursor.is_empty()&&seen.insert(cursor){
        if let Some(key)=cursor.strip_prefix("catalog-root:"){
            if LEGACY_GROUPS.iter().any(|(id,_)|*id==key)||profiles.iter().any(|r|business_catalog_key(r)==key){
                return Some(key.to_owned());
            }
        }
        cursor=cats.iter().find(|r|field(r,"id")==cursor).map(|r|field(r,"parentId"))?;
    }
    None
}
pub fn catalog_group_name<'a>(state:&'a Value,key:&'a str)->&'a str{
    rows(&state["settings"],"businessProfiles").iter()
        .find(|r|business_catalog_key(r)==key).map(|r|field(r,"name"))
        .or_else(||LEGACY_GROUPS.iter().find(|(k,_)|*k==key).map(|(_,name)|*name))
        .unwrap_or(key)
}
pub fn registered_catalog_groups(state:&Value)->Vec<(String,String)>{
    rows(&state["settings"],"businessProfiles").iter().filter(|r|r["active"]!=false)
        .map(|r|(business_catalog_key(r).to_owned(),field(r,"name").to_owned()))
        .filter(|(key,name)|!key.is_empty()&&!name.is_empty()).collect()
}
pub fn resolve_catalog_group(state:&Value,raw:&str)->Result<String,String>{
    let groups=registered_catalog_groups(state);
    let matches=groups.iter().filter(|(key,name)|key==raw||name==raw).collect::<Vec<_>>();
    if matches.len()==1{return Ok(matches[0].0.clone());}
    // A pre-directory legacy file may still be reviewed against its original
    // legacy catalog. Never use this path in a newly configured directory.
    if groups.is_empty()&&state["settings"].get("businessProfiles").is_none(){
        if let Some((key,_))=LEGACY_GROUPS.iter().find(|(key,name)|*key==raw||*name==raw){
            if catalog_roots(state).iter().any(|r|field(r,"id")==category_root_id(key)){
                return Ok((*key).to_owned());
            }
        }
    }
    Err("등록된 사용 중인 상품군을 확인하세요.".into())
}

use crate::rules::catalog_membership::archived_product as archived;

/// The registered directory owns new identities; an existing raw catalog
/// (including missing legacy fields) may only be repaired by migration.
pub fn validate_product_catalog_identity(state:&Value,product:&Value,prior:Option<&Value>)->Result<(),String>{
    if state["settings"].get("businessProfiles").is_none(){return Ok(());}
    if let Some(old)=prior{
        if old.get("catalog")!=product.get("catalog"){
            return Err("기존 상품군은 변경할 수 없습니다.".into());
        }
    }else if crate::registered_product(product)&&
        !registered_catalog_groups(state).iter().any(|(key,_)|key==field(product,"catalog")){
        return Err("등록된 사용 중인 상품군을 확인하세요.".into());
    }
    Ok(())
}
struct CategoryGraph<'a>{
    by_id:HashMap<&'a str,&'a Value>,
    parents:HashSet<&'a str>,
    duplicates:HashSet<&'a str>,
    roots:HashSet<String>,
    unavailable_roots:HashSet<String>,
}
impl<'a> CategoryGraph<'a>{
    fn new(state:&'a Value)->Self{
        let roots:HashSet<String>=catalog_roots(state).iter().map(|r|field(r,"id").to_owned()).collect();
        let unavailable_roots=if state["settings"].get("businessProfiles").is_some(){
            let active=registered_catalog_groups(state).iter().map(|(key,_)|category_root_id(key)).collect::<HashSet<_>>();
            roots.difference(&active).cloned().collect()
        }else{HashSet::new()};
        let mut graph=Self{by_id:HashMap::new(),parents:HashSet::new(),duplicates:HashSet::new(),
            roots,unavailable_roots};
        for c in rows(state,"categories"){
            let id=field(c,"id");
            if graph.by_id.insert(id,c).is_some(){graph.duplicates.insert(id);}
            let parent=field(c,"parentId");
            if !parent.is_empty(){graph.parents.insert(parent);}
        }
        graph
    }
    fn path(&self,id:&str)->Result<Vec<String>,String>{self.path_inner(id,true)}
    fn path_inner(&self,id:&str,active_only:bool)->Result<Vec<String>,String>{
        let mut current=id;
        let mut result=Vec::new();
        let mut seen=HashSet::new();
        while !current.is_empty(){
            if !seen.insert(current.to_owned())||self.duplicates.contains(current){
                return Err(format!("순환 또는 중복 분류 ID: {current}"));
            }
            result.push(current.to_owned());
            if let Some(c)=self.by_id.get(current){
                if active_only&&(c["active"]==false||!field(c,"deletedAt").is_empty()){
                    return Err(format!("비활성 분류: {current}"));
                }
                current=field(c,"parentId");
            }else if self.roots.contains(current){
                break;
            }else{
                return Err(format!("존재하지 않는 분류: {current}"));
            }
        }
        Ok(result)
    }
    fn depth(&self,id:&str)->Result<usize,String>{
        let path=self.path_inner(id,false)?;
        Ok(path.len().saturating_sub(usize::from(path.last().is_some_and(|r|self.roots.contains(r)))))
    }
    // Keep the specific assigned ID and root in the finding so a retained
    // historical mismatch cannot authorize moving it to another business.
    fn group_issues(&self,product:&Value)->BTreeSet<String>{
        if archived(product){return BTreeSet::new();}
        rows(product,"categories").iter().filter_map(|v|{
            let id=v.as_str()?;
            let path=self.path(id).ok()?;
            let root=path.last().filter(|root|self.roots.contains(*root))?;
            let key=root.strip_prefix("catalog-root:")?;
            (key!=product_catalog_key(product)).then(||format!("상품군과 카테고리가 일치하지 않습니다: {id} ({root})"))
        }).collect()
    }
    fn issues(&self,product:&Value)->BTreeSet<String>{
        let mut issues=BTreeSet::new();
        if archived(product){return issues;}
        let ids=match product.get("categories"){
            None|Some(Value::Null)=>return issues,
            Some(Value::Array(ids))=>ids,
            _=>{issues.insert("카테고리 목록 형식 오류".into());return issues;}
        };
        let mut assignments=HashSet::new();
        let mut ancestors=HashSet::new();
        for raw in ids{
            let Some(id)=raw.as_str().filter(|v|!v.trim().is_empty())else{
                issues.insert("카테고리 ID 형식 오류".into());continue;
            };
            assignments.insert(id);
            match self.path(id){
                Ok(path)=>{
                    if path.last().is_some_and(|root|self.unavailable_roots.contains(root)){
                        issues.insert(format!("사용 중인 사업자 분류를 선택하세요: {id}"));
                    }
                    let depth=path.len().saturating_sub(usize::from(path.last().is_some_and(|r|self.roots.contains(r))));
                    if depth>MAX_CATEGORY_DEPTH{
                        issues.insert(format!("카테고리 최대 4단계 초과: {id}"));
                    }
                    ancestors.extend(path.into_iter().skip(1));
                },
                Err(error)=>{issues.insert(error);}
            }
        }
        for id in assignments{
            if !ancestors.contains(id)&&(self.parents.contains(id)||self.roots.contains(id)){
                issues.insert(format!("최하위가 아닌 분류: {id}"));
            }
        }
        issues
    }
}
fn reject(product:&Value,issues:&BTreeSet<String>)->Result<(),String>{
    if issues.is_empty(){return Ok(());}
    Err(format!("상품 '{}'의 카테고리를 확인하세요. 활성 최하위 분류에만 배정할 수 있습니다. ({})",
        field(product,"name"),issues.iter().cloned().collect::<Vec<_>>().join(", ")))
}

/// Editor/registration/preview checks use the same rules as persistence.
/// Existing unchanged assignments may be edited in unrelated fields.
pub fn validate_product_assignment(state:&Value,product:&Value)->Result<(),String>{
    let original=rows(state,"products").iter().find(|p|field(p,"id")==field(product,"id"));
    if original.is_some_and(|p|p.get("categories")==product.get("categories")&&archived(p)==archived(product)){
        return Ok(());
    }
    let graph=CategoryGraph::new(state);
    reject(product,&graph.issues(product))?;
    let old=original.map(|p|graph.group_issues(p)).unwrap_or_default();
    reject(product,&graph.group_issues(product).difference(&old).cloned().collect())
}

/// Authoritative pre-commit guard. New/changed assignments must be valid;
/// a topology change cannot introduce a violation for an unchanged product.
/// Existing legacy defects do not block unrelated orders or price edits.
pub fn validate_category_transition(before:&Value,next:&Value)->Result<(),String>{
    let topology_changed=before.get("categories")!=next.get("categories");
    if !topology_changed&&before.get("products")==next.get("products"){return Ok(());}
    let old_graph=CategoryGraph::new(before);
    let new_graph=CategoryGraph::new(next);
    // The topology rule includes empty branches, not only assigned products.
    // Every category change must leave the resulting hierarchy within four levels.
    if topology_changed{
        for cat in rows(next,"categories"){
            let id=field(cat,"id");
            if let Ok(depth)=new_graph.depth(id){
                if depth>MAX_CATEGORY_DEPTH{
                    return Err(format!("카테고리는 최대 4단계까지 등록할 수 있습니다: {}",field(cat,"name")));
                }
            }
        }
    }
    let originals:HashMap<_,_>=rows(before,"products").iter().map(|p|(field(p,"id"),p)).collect();
    for p in rows(next,"products"){
        let original=originals.get(field(p,"id")).copied();
        if original!=Some(p){validate_product_catalog_identity(next,p,original)?;}
        if archived(p){continue;}
        let changed=original.is_none_or(|old|old.get("categories")!=p.get("categories")||archived(old));
        if changed||topology_changed{
            let old=original.map(|p|old_graph.group_issues(p)).unwrap_or_default();
            reject(p,&new_graph.group_issues(p).difference(&old).cloned().collect())?;
        }
        if changed{
            reject(p,&new_graph.issues(p))?;
        }else if topology_changed{
            let old=old_graph.issues(original.unwrap());
            let new=new_graph.issues(p);
            let added=new.difference(&old).cloned().collect::<BTreeSet<_>>();
            reject(p,&added)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests{
    use super::*;
    use serde_json::json;
    fn fixture()->Value{
        json!({"categories":[
            {"id":"parent","parentId":"catalog-root:BANDOSTAND"},
            {"id":"leaf","parentId":"parent"},
            {"id":"sibling","parentId":"parent"},
            {"id":"other","parentId":"catalog-root:BANDOSTAND"},
            {"id":"inactive","active":false},
            {"id":"hidden","parentId":"inactive"}
        ],"products":[{"id":"p","name":"상품","categories":["parent","leaf","other"],"price":1}]})
    }
    #[test]
    fn legacy_path_and_multiple_leaves_are_valid_but_direct_parent_is_not(){
        let s=fixture();
        for ids in [json!(["parent","leaf","other"]),json!(["leaf","sibling"]),json!([])]{
            assert!(validate_product_assignment(&s,&json!({"id":"new","categories":ids})).is_ok());
        }
        for ids in [json!(["parent"]),json!(["parent","other"]),json!(["missing"]),
            json!(["hidden"]),json!(["catalog-root:BANDOSTAND"]),json!([123])]{
            assert!(validate_product_assignment(&s,&json!({"id":"new","categories":ids})).is_err());
        }
    }
    #[test]
    fn topology_cannot_create_nonleaf_assignment_without_transfer(){
        let s=fixture();
        let mut next=s.clone();
        next["categories"].as_array_mut().unwrap().push(json!({"id":"new","parentId":"other"}));
        assert!(validate_category_transition(&s,&next).is_err());
        next["products"][0]["categories"]=json!(["parent","leaf","new"]);
        assert!(validate_category_transition(&s,&next).is_ok());
    }
    #[test]
    fn new_invalid_assignment_and_removed_category_are_rejected_but_price_change_is_allowed(){
        let s=fixture();
        let mut next=s.clone();
        next["products"].as_array_mut().unwrap().push(json!({"id":"bad","categories":["parent"]}));
        assert!(validate_category_transition(&s,&next).is_err());
        let mut next=s.clone();
        next["categories"].as_array_mut().unwrap().retain(|c|c["id"]!="leaf");
        assert!(validate_category_transition(&s,&next).is_err());
        let mut old=s.clone();
        old["products"][0]["categories"]=json!(["parent"]);
        let mut next=old.clone();
        next["products"][0]["price"]=json!(2);
        assert!(validate_category_transition(&old,&next).is_ok());
        next["products"][0]["categories"]=json!(["leaf"]);
        assert!(validate_category_transition(&old,&next).is_ok());
    }

    #[test]
    fn directory_catalog_and_cross_business_assignments_are_guarded_at_transition(){
        let mut before=json!({"settings":{"businessProfiles":[
            {"id":"a","name":"업체 A","active":true},{"id":"b","name":"업체 B","active":true},
            {"id":"inactive","name":"중지 업체","active":false}]},
            "categories":[{"id":"a-leaf","parentId":"catalog-root:a"},
                          {"id":"b-leaf","parentId":"catalog-root:b"}],
            "products":[{"id":"p","catalog":"a","categories":["a-leaf"]}]});
        let mut next=before.clone();
        next["products"][0]["categories"]=json!(["b-leaf"]);
        assert!(validate_product_assignment(&before,&next["products"][0]).is_err());
        assert!(validate_category_transition(&before,&next).is_err());
        next=before.clone();
        next["categories"][0]["parentId"]=json!("catalog-root:b");
        assert!(validate_category_transition(&before,&next).is_err());
        next=before.clone();
        next["products"][0]["catalog"]=json!("b");
        assert!(validate_category_transition(&before,&next).is_err());
        next["products"][0]["deletedAt"]=json!("now");
        assert!(validate_category_transition(&before,&next).is_err());
        next=before.clone();
        next["products"][0]["deletedAt"]=json!("now");
        assert!(validate_category_transition(&before,&next).is_ok());
        for catalog in [Value::Null,json!("inactive"),json!("업체 A"),json!("BANDOSTAND"),json!("a")]{
            let mut next=before.clone();
            let valid=catalog==json!("a");
            next["products"].as_array_mut().unwrap().push(json!({"id":"new","catalog":catalog,"categories":[]}));
            assert_eq!(validate_category_transition(&before,&next).is_ok(),valid);
        }
        // Retained historic cross-group links do not block unrelated edits,
        // and their explicit repair is allowed.
        before["products"][0]["categories"]=json!(["b-leaf"]);
        next=before.clone();
        next["products"][0]["name"]=json!("수정");
        assert!(validate_category_transition(&before,&next).is_ok());
        next["products"][0]["categories"]=json!(["b-leaf","a-leaf"]);
        assert!(validate_product_assignment(&before,&next["products"][0]).is_ok());
        assert!(validate_category_transition(&before,&next).is_ok());
        next["products"][0]["categories"]=json!(["a-leaf"]);
        assert!(validate_category_transition(&before,&next).is_ok());
    }
}
