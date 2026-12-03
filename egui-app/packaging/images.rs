//! Explicit maintenance image pack. Compare with the source hashes, not
//! merely with another copy of the staged bytes.
use super::{Result,fail,archive,policy,read_json,write_json,copy_file};
use std::{collections::{BTreeMap,BTreeSet},fs,path::Path};
use serde_json::json;
type Hashes=BTreeMap<String,String>;
pub fn stage(repo:&Path,stage:&Path)->Result<Hashes>{
    let map=read_json(&repo.join("src/tauri-product-images.json"))?;
    let object=map.as_object().ok_or("Invalid product image map")?;
    let names=object.values().map(|v|v.as_str().ok_or("Invalid image filename")).collect::<std::result::Result<BTreeSet<_>,_>>()?;
    if names.is_empty(){return fail("Product image map empty");}
    let dir=stage.join("product-images");fs::create_dir(&dir)?;
    let mut hashes=Hashes::new();
    for name in names{
        if !policy::image_name(name){return fail("Invalid product image name");}
        let source=repo.join("public/product-images").join(name);
        if archive::regular(&source)?.len()==0{return fail("Empty product image");}
        let hash=archive::hash_file(&source)?;
        copy_file(&source,&dir.join(name))?;
        hashes.insert(name.to_owned(),hash);
    }
    let manifest=hashes.iter().map(|(name,hash)|(name.clone(),hash.to_uppercase())).collect::<BTreeMap<_,_>>();
    write_json(&dir.join("bando-image-pack.json"),&json!(manifest))?;
    Ok(hashes)
}
pub fn verify(packed:&Hashes,source:Option<&Hashes>)->Result<()>{
    let names=packed.keys().filter(|p|p.starts_with("product-images/")).count();
    match source{
        None=>{if names!=0{return fail("Ordinary ZIP unexpectedly includes image migration");}}
        Some(expected)=>{
            if names!=expected.len()+1||!packed.contains_key("product-images/bando-image-pack.json"){return fail("Unexpected image pack inventory");}
            for (name,hash) in expected{
                if packed.get(&format!("product-images/{name}"))!=Some(hash){return fail(format!("Extracted image SHA256 differs from original: {name}"));}
            }
        }
    }
    Ok(())
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn source_hash_mismatch_blocks_even_if_stage_and_zip_agree(){
        let s=crate::Scratch::new(&std::env::temp_dir()).unwrap();
        let repo=s.0.join("repo");let stage_root=s.0.join("stage");
        fs::create_dir_all(repo.join("src")).unwrap();fs::create_dir_all(repo.join("public/product-images")).unwrap();fs::create_dir(&stage_root).unwrap();
        write_json(&repo.join("src/tauri-product-images.json"),&json!({"one":"one.png"})).unwrap();
        fs::write(repo.join("public/product-images/one.png"),b"original").unwrap();
        let originals=stage(&repo,&stage_root).unwrap();
        let ok=archive::package_hashes(&stage_root,false).unwrap();
        verify(&ok,Some(&originals)).unwrap();
        assert!(verify(&ok,None).is_err());
        fs::write(stage_root.join("product-images/one.png"),b"modified").unwrap();
        let changed=archive::package_hashes(&stage_root,false).unwrap();
        assert!(verify(&changed,Some(&originals)).is_err());
    }
}
