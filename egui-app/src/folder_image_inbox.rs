//! Explicit new-order folder intake and confirmed-order image archival.
//! Only stable local images reach OCR; cancellation never removes a file.
use crate::clipboard_intake::ClipboardImage;
use eframe::egui::Context;
use sha2::{Digest,Sha256};
use std::{collections::{HashSet,VecDeque},fs,io::{Cursor,Read},
    path::{Path,PathBuf},sync::{Arc,mpsc,atomic::{AtomicBool,Ordering}}};
#[cfg(windows)]
use std::{collections::HashMap,time::{Duration,Instant,SystemTime}};

const MAX_FILE:u64=15_000_000;
const MAX_PIXELS:u64=6_000_000;

fn supported(path:&Path)->bool{
    path.file_name().and_then(|s|s.to_str()).is_some_and(|name|
        !name.starts_with('.')&&name.len()<240) &&
    path.extension().and_then(|s|s.to_str()).is_some_and(|ext|
        ["png","jpg","jpeg","bmp"].iter().any(|allowed|ext.eq_ignore_ascii_case(allowed)))
}
fn fingerprint(path:&Path,bytes:&[u8])->String{
    let mut hash=Sha256::new();
    hash.update(path.to_string_lossy().as_bytes());
    hash.update([0]);
    hash.update(bytes);
    format!("{:x}",hash.finalize())
}
fn read_image(root:&Path,path:&Path)->Result<(PathBuf,Vec<u8>),String>{
    if !supported(path){return Err("지원하지 않는 발주 이미지 형식입니다.".into());}
    let metadata=fs::symlink_metadata(path).map_err(|e|e.to_string())?;
    if !metadata.file_type().is_file()||metadata.len()==0||metadata.len()>MAX_FILE{
        return Err("발주 이미지 파일 형식 또는 크기를 확인하세요.".into());
    }
    let actual=path.canonicalize().map_err(|e|e.to_string())?;
    if actual.parent()!=Some(root){return Err("설정한 수신 폴더 밖의 파일은 읽지 않습니다.".into());}
    let mut bytes=Vec::new();
    fs::File::open(&actual).map_err(|e|e.to_string())?.take(MAX_FILE+1)
        .read_to_end(&mut bytes).map_err(|e|e.to_string())?;
    let after=fs::symlink_metadata(path).map_err(|e|e.to_string())?;
    if !after.file_type().is_file()||bytes.len() as u64!=metadata.len()
        ||after.len()!=metadata.len()||after.modified().ok()!=metadata.modified().ok()
        ||path.canonicalize().ok().as_ref()!=Some(&actual){
        return Err("발주 이미지가 아직 저장 중이거나 변경되었습니다.".into());
    }
    Ok((actual,bytes))
}
#[derive(Clone,Debug)]
pub(crate) struct Candidate{root:PathBuf,path:PathBuf,pub key:String}
impl Candidate{
    pub(crate) fn decode(&self)->Result<ClipboardImage,String>{
        let (path,bytes)=read_image(&self.root,&self.path)?;
        if fingerprint(&path,&bytes)!=self.key{return Err("수신 이미지가 변경되었습니다. 다시 확인하세요.".into());}
        let reader=image::ImageReader::new(Cursor::new(&bytes)).with_guessed_format().map_err(|e|e.to_string())?;
        let format=reader.format().ok_or("지원하지 않는 이미지 형식입니다.")?;
        if !matches!(format,image::ImageFormat::Png|image::ImageFormat::Jpeg|image::ImageFormat::Bmp){
            return Err("PNG, JPG, BMP 이미지만 자동 접수할 수 있습니다.".into());
        }
        let (w,h)=reader.into_dimensions().map_err(|e|e.to_string())?;
        if w==0||h==0||u64::from(w)*u64::from(h)>MAX_PIXELS{
            return Err("수신 이미지 해상도가 허용 범위를 초과했습니다.".into());
        }
        let rgba=image::load_from_memory_with_format(&bytes,format).map_err(|e|e.to_string())?.into_rgba8();
        Ok(ClipboardImage{width:rgba.width() as usize,height:rgba.height() as usize,rgba:rgba.into_raw()})
    }
}
type Message=Result<Candidate,String>;
#[derive(Default)]
pub(crate) struct Watch{
    folder:Option<String>,stop:Option<Arc<AtomicBool>>,
    receiver:Option<mpsc::Receiver<Message>>,queue:VecDeque<Candidate>,seen:HashSet<String>,
    error:Option<String>,deferred:bool,
}
impl Watch{
    pub(crate) fn sync(&mut self,folder:Option<&str>,ctx:&Context){
        if self.folder.as_deref()==folder{return;}
        self.stop();
        self.folder=folder.map(str::to_owned);
        let Some(folder)=self.folder.clone() else{return;};
        let stop=Arc::new(AtomicBool::new(false));
        let signal=Arc::clone(&stop);
        let (tx,rx)=mpsc::channel();
        self.stop=Some(stop);
        self.receiver=Some(rx);
        let ctx=ctx.clone();
        std::thread::spawn(move||{
            if let Err(error)=run(&folder,&signal,&tx,&ctx){
                let _=tx.send(Err(error));ctx.request_repaint();
            }
        });
    }
    fn stop(&mut self){
        if let Some(stop)=self.stop.take(){stop.store(true,Ordering::Release);}
        self.receiver=None;self.queue.clear();self.seen.clear();self.error=None;self.deferred=false;
    }
    pub(crate) fn poll(&mut self){
        loop{
            match self.receiver.as_ref().map(|rx|rx.try_recv()){
                Some(Ok(Ok(item)))=>{if self.seen.insert(item.key.clone()){self.queue.push_back(item);}},
                Some(Ok(Err(error)))=>{self.error=Some(error);self.deferred=true;},
                Some(Err(mpsc::TryRecvError::Disconnected))=>{self.receiver=None;break;},
                _=>break,
            }
        }
    }
    pub(crate) fn take(&mut self)->Option<Candidate>{self.queue.pop_front()}
    pub(crate) fn defer(&mut self,error:Option<String>){
        self.deferred=true;
        if let Some(error)=error{self.error=Some(error);}
    }
    pub(crate) fn error(&self)->Option<&str>{self.error.as_deref()}
    pub(crate) fn retry_available(&self)->bool{self.deferred}
    pub(crate) fn retry(&mut self){
        self.stop();self.folder=None;
    }
}
impl Drop for Watch{fn drop(&mut self){self.stop();}}

#[cfg(not(windows))]
fn run(_folder:&str,_stop:&AtomicBool,_tx:&mpsc::Sender<Message>,_ctx:&Context)->Result<(),String>{
    Err("발주 이미지 자동 수신은 Windows에서 지원합니다.".into())
}
#[cfg(windows)]
#[derive(Clone,Copy,PartialEq,Eq)]
struct Stamp{len:u64,modified:SystemTime}
#[cfg(windows)]
fn stamp(path:&Path)->Option<Stamp>{
    let m=fs::symlink_metadata(path).ok()?;
    if !m.file_type().is_file()||m.len()==0||m.len()>MAX_FILE{return None;}
    Some(Stamp{len:m.len(),modified:m.modified().ok()?})
}
#[cfg(windows)]
fn scan(root:&Path,seen:&mut HashMap<PathBuf,(Stamp,bool)>,mut accepted:impl FnMut(&str)->Result<bool,String>,
        stop:&AtomicBool,tx:&mpsc::Sender<Message>,ctx:&Context)->Result<bool,String>{
    let mut rows=fs::read_dir(root).map_err(|e|e.to_string())?
        .collect::<Result<Vec<_>,_>>().map_err(|e|e.to_string())?;
    rows.sort_by_key(|entry|entry.file_name());
    let mut active=HashSet::new();
    let mut pending=false;
    for entry in rows{
        if stop.load(Ordering::Acquire){return Ok(false);}
        let path=entry.path();
        if !supported(&path){continue;}
        let Some(current)=stamp(&path) else{continue;};
        active.insert(path.clone());
        match seen.get(&path){
            Some((prior,true)) if *prior==current=>continue,
            Some((prior,false)) if *prior==current=>{},
            _=>{seen.insert(path,(current,false));pending=true;continue;}
        }
        // Hash only after a second unchanged observation, not during idle.
        let result=read_image(root,&path).and_then(|(actual,bytes)|{
            let key=fingerprint(&actual,&bytes);
            Ok(Candidate{root:root.to_path_buf(),path:actual,key})
        });
        // If the file changed after the observation, wait for stability
        // again rather than delivering a newly replaced file immediately.
        if stamp(&path)!=Some(current){
            seen.remove(&path);pending=true;continue;
        }
        seen.insert(path,(current,true));
        match result{
            Ok(item)=>if !accepted(&item.key)?{
                if tx.send(Ok(item)).is_err(){return Ok(false);}
                ctx.request_repaint();
            },
            Err(error)=>{
                if tx.send(Err(format!("발주 이미지 수신 실패: {error}"))).is_err(){return Ok(false);}
                ctx.request_repaint();
            }
        }
    }
    seen.retain(|path,_|active.contains(path));
    Ok(pending)
}

#[cfg(windows)]
fn run(folder:&str,stop:&AtomicBool,tx:&mpsc::Sender<Message>,ctx:&Context)->Result<(),String>{
    let path=Path::new(folder);
    if !path.is_absolute(){return Err("발주 이미지 수신 폴더는 절대 경로여야 합니다.".into());}
    let root=path.canonicalize().map_err(|_|"발주 이미지 수신 폴더를 찾을 수 없습니다.")?;
    if !root.is_dir(){return Err("발주 이미지 수신 폴더가 아닙니다.".into());}
    let store=crate::preview_store::PreviewStore::initialize()?;
    let mut seen=HashMap::new();
    let mut due=Instant::now();
    let mut first=true;
    while !stop.load(Ordering::Acquire){
        if Instant::now()>=due{
            let pending=scan(&root,&mut seen,|key|store.folder_image_accepted(key),stop,tx,ctx)?;
            // The first explicit attempt can verify a file's stability
            // promptly; subsequent idle checks occur every five seconds.
            let interval=if first&&pending{Duration::from_millis(750)}else{Duration::from_secs(5)};
            first=false;
            due=Instant::now()+interval;
        }
        std::thread::sleep(due.saturating_duration_since(Instant::now()).min(Duration::from_millis(250)));
    }
    Ok(())
}

// After the operating order has committed, use its authoritative client
// and the shared archive root. Never overwrite an image, never remove
// the inbox copy before a verified and flushed destination exists.
pub(crate) fn archive_confirmed(state:&serde_json::Value,key:&str,client_id:&str)->Result<(),String>{
    let settings=&state["settings"];
    let inbox=settings["orderImageInboxDirectory"].as_str().filter(|v|!v.trim().is_empty())
        .or_else(||settings["orderImageInboxPausedDirectory"].as_str().filter(|v|!v.trim().is_empty()))
        .ok_or("기존 발주 이미지 수신 폴더를 확인할 수 없습니다.")?;
    let root=crate::excel_service::archive_root(state)?;
    let client=state["clients"].as_array().into_iter().flatten()
        .find(|v|v["id"].as_str()==Some(client_id))
        .and_then(|v|v["name"].as_str()).filter(|v|!v.trim().is_empty())
        .ok_or("확정 거래처명을 확인하지 못했습니다.")?;
    archive_image_at(Path::new(inbox),&root,key,client,&chrono::Local::now().format("%Y-%m-%d").to_string())
}

fn archive_image_at(inbox:&Path,root:&Path,key:&str,client:&str,day:&str)->Result<(),String>{
    use std::io::Write;
    let inbox=inbox.canonicalize().map_err(|_|"발주 이미지 수신 폴더 확인 실패")?;
    let root=root.canonicalize().map_err(|_|"공동 저장소 경로 확인 실패")?;
    let dir=root.join("발주 이미지");
    if dir.starts_with(&inbox){return Err("발주 이미지 보관 폴더는 수신 폴더 외부에 있어야 합니다.".into())}
    let mut found=None;
    for entry in fs::read_dir(&inbox).map_err(|_|"수신 폴더 조회 실패")?{
        let path=entry.map_err(|_|"수신 파일 조회 실패")?.path();
        if let Ok((actual,bytes))=read_image(&inbox,&path){
            if fingerprint(&actual,&bytes)==key{found=Some((actual,bytes));break;}
        }
    }
    let (source,bytes)=found.ok_or("확정된 발주 이미지 원본을 찾지 못했습니다.")?;
    fs::create_dir_all(&dir).map_err(|_|"발주 이미지 보관 폴더 생성 실패")?;
    let meta=fs::symlink_metadata(&dir).map_err(|_|"보관 폴더 확인 실패")?;
    if !meta.file_type().is_dir()||dir.canonicalize().ok().as_ref()!=Some(&dir){
        return Err("공동 저장소의 보관 폴더 경로가 변경되었습니다.".into())
    }
    let name:String=client.trim().chars().take(80).map(|c|
        if c.is_control()||"<>:\"/\\|?*".contains(c){'_'}else{c}).collect();
    let name=name.trim_matches(|c:char|c==' '||c=='.');
    let name=if name.is_empty(){"거래처"}else{name};
    let ext=source.extension().and_then(|v|v.to_str()).ok_or("이미지 확장자 오류")?;
    #[cfg(windows)]
    let _source_handle={
        use std::os::windows::fs::OpenOptionsExt;
        fs::OpenOptions::new().read(true).share_mode(1|4).open(&source)
            .map_err(|_|"원본 이미지가 사용 중입니다. 수신 폴더에 유지했습니다.")?
    };
    let (_,latest)=read_image(&inbox,&source)?;
    if latest!=bytes{return Err("발주 이미지가 변경되어 이동하지 않았습니다.".into())}
    for n in 1..=10000{
        let suffix=if n==1{String::new()}else{format!("-{n}")};
        let dest=dir.join(format!("{name}-{day}{suffix}.{ext}"));
        let mut file=match fs::OpenOptions::new().write(true).create_new(true).open(&dest){
            Ok(file)=>file,
            Err(e) if e.kind()==std::io::ErrorKind::AlreadyExists=>continue,
            Err(_)=>return Err("공동 저장소에 이미지 파일을 생성하지 못했습니다.".into()),
        };
        let wrote=file.write_all(&bytes).and_then(|_|file.sync_all());
        drop(file);
        if wrote.is_err()||fs::read(&dest).ok().as_deref()!=Some(bytes.as_slice()){
            let _=fs::remove_file(&dest);
            return Err("이미지 보관 파일 검증 실패. 원본을 유지했습니다.".into())
        }
        let (_,latest)=read_image(&inbox,&source)?;
        if latest!=bytes{return Err("이미지가 변경되었습니다. 수신 원본과 보관 사본을 유지했습니다.".into())}
        fs::remove_file(&source).map_err(|_|"보관 사본은 저장됐지만 수신 원본을 이동하지 못했습니다.")?;
        return Ok(())
    }
    Err("동일 이름의 이미지 보관 파일이 너무 많습니다.".into())
}

#[cfg(test)]
mod folder_image_inbox_tests{
    use super::*;
    #[test]
    fn identity_is_scoped_to_path_and_exact_bytes(){
        let a=Path::new("folder-a/one.png");
        assert_eq!(fingerprint(a,b"same"),fingerprint(a,b"same"));
        assert_ne!(fingerprint(a,b"same"),fingerprint(a,b"changed"));
        assert_ne!(fingerprint(a,b"same"),fingerprint(Path::new("folder-b/one.png"),b"same"));
        assert!(supported(Path::new("a.JPEG")));
        assert!(!supported(Path::new("a.xlsx")));
        assert!(!supported(Path::new(".hidden.png")));
    }
    #[test]
    fn changed_or_outside_image_cannot_reach_ocr(){
        let dir=std::env::temp_dir().join(format!("bando-image-inbox-{}",uuid::Uuid::new_v4()));
        fs::create_dir(&dir).unwrap();
        let root=dir.canonicalize().unwrap();
        let path=root.join("sample.png");
        image::RgbaImage::from_pixel(2,2,image::Rgba([255,255,255,255])).save(&path).unwrap();
        let (actual,bytes)=read_image(&root,&path).unwrap();
        let item=Candidate{root:root.clone(),path:actual.clone(),key:fingerprint(&actual,&bytes)};
        assert_eq!(item.decode().unwrap().width,2);
        fs::write(&path,b"changed").unwrap();
        assert!(item.decode().is_err());
        assert!(read_image(root.parent().unwrap(),&path).is_err());
        fs::remove_dir_all(dir).unwrap();
    }
    #[cfg(windows)]
    #[test]
    fn initial_and_changed_files_wait_for_two_stable_observations_and_accepted_keys_are_skipped(){
        let dir=std::env::temp_dir().join(format!("bando-watch-scan-{}",uuid::Uuid::new_v4()));
        fs::create_dir(&dir).unwrap();
        let root=dir.canonicalize().unwrap();
        let path=root.join("new.png");
        fs::write(&path,b"first synthetic").unwrap();
        let mut seen=HashMap::new();
        let stop=AtomicBool::new(false);
        let (tx,rx)=mpsc::channel();
        let ctx=Context::default();
        assert!(scan(&root,&mut seen,|_|Ok(false),&stop,&tx,&ctx).unwrap());
        assert!(rx.try_recv().is_err());
        assert!(!scan(&root,&mut seen,|_|Ok(false),&stop,&tx,&ctx).unwrap());
        let first=rx.try_recv().unwrap().unwrap();
        assert!(rx.try_recv().is_err());
        fs::write(&path,b"second synthetic, different size").unwrap();
        assert!(scan(&root,&mut seen,|_|Ok(false),&stop,&tx,&ctx).unwrap());
        assert!(rx.try_recv().is_err());
        assert!(!scan(&root,&mut seen,|_|Ok(false),&stop,&tx,&ctx).unwrap());
        let second=rx.try_recv().unwrap().unwrap();
        assert_ne!(first.key,second.key);
        // A new watcher (restart) sees the file, but the committed key wins.
        seen.clear();
        assert!(scan(&root,&mut seen,|key|Ok(key==second.key),&stop,&tx,&ctx).unwrap());
        assert!(!scan(&root,&mut seen,|key|Ok(key==second.key),&stop,&tx,&ctx).unwrap());
        assert!(rx.try_recv().is_err());
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn retry_discards_old_folder_queue_and_releases_deferred_state(){
        let mut watch=Watch::default();
        watch.folder=Some("old-folder".into());
        watch.defer(Some("synthetic error".into()));
        assert!(watch.retry_available());
        assert!(watch.error().is_some());
        watch.retry();
        assert!(watch.folder.is_none());
        assert!(!watch.retry_available());
        assert!(watch.error().is_none());
    }
    #[test]
    fn confirmed_archive_renames_without_overwriting_and_preserves_failed_source(){
        let dir=std::env::temp_dir().join(format!("bando-image-archive-{}",uuid::Uuid::new_v4()));
        fs::create_dir(&dir).unwrap();
        let inbox=dir.join("inbox");
        let shared=dir.join("shared");
        fs::create_dir(&inbox).unwrap();
        fs::create_dir(&shared).unwrap();
        let inbox=inbox.canonicalize().unwrap();
        let source=inbox.join("one.png");
        fs::write(&source,b"original").unwrap();
        let key=fingerprint(&source,b"original");
        assert!(archive_image_at(&inbox,&shared.join("missing"),&key,"거래처","2026-11-30").is_err());
        assert!(source.exists());
        archive_image_at(&inbox,&shared,&key,"거래처","2026-11-30").unwrap();
        assert!(!source.exists());
        let target=shared.join("발주 이미지");
        assert_eq!(fs::read(target.join("거래처-2026-11-30.png")).unwrap(),b"original");
        fs::write(&source,b"second").unwrap();
        archive_image_at(&inbox,&shared,&fingerprint(&source,b"second"),"거래처","2026-11-30").unwrap();
        assert_eq!(fs::read(target.join("거래처-2026-11-30-2.png")).unwrap(),b"second");
        fs::remove_dir_all(dir).unwrap();
    }
}
