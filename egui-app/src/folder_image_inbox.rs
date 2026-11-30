//! Native event-driven folder intake. No orders, clipboard writes, or image
//! deletion. Only stable local images are handed to the existing OCR review.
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
    pub(crate) fn inbox(&self)->String{self.root.to_string_lossy().into_owned()}
    pub(crate) fn source_path(&self)->String{self.path.to_string_lossy().into_owned()}
    #[cfg(test)]
    pub(crate) fn synthetic(root:PathBuf,key:String)->Self{
        Self{path:root.join("synthetic.png"),root,key}
    }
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
mod native{
    use std::{io,path::Path,os::windows::ffi::OsStrExt};
    #[link(name="kernel32")]
    unsafe extern "system"{
        fn FindFirstChangeNotificationW(path:*const u16,subtree:i32,filter:u32)->isize;
        fn FindNextChangeNotification(handle:isize)->i32;
        fn FindCloseChangeNotification(handle:isize)->i32;
        fn WaitForSingleObject(handle:isize,milliseconds:u32)->u32;
    }
    pub(super) struct Change(isize);
    impl Change{
        pub(super) fn open(path:&Path)->Result<Self,String>{
            let path:Vec<u16>=path.as_os_str().encode_wide().chain(Some(0)).collect();
            // File name, size, last-write and creation. No recursive watch.
            let handle=unsafe{FindFirstChangeNotificationW(path.as_ptr(),0,0x01|0x08|0x10|0x40)};
            if handle==-1||handle==0{return Err(io::Error::last_os_error().to_string());}
            Ok(Self(handle))
        }
        pub(super) fn wait(&self,milliseconds:u32)->Result<bool,String>{
            match unsafe{WaitForSingleObject(self.0,milliseconds)}{
                0=>{if unsafe{FindNextChangeNotification(self.0)}==0{
                    Err(io::Error::last_os_error().to_string())
                }else{Ok(true)}},
                258=>Ok(false),
                _=>Err(io::Error::last_os_error().to_string())
            }
        }
    }
    impl Drop for Change{fn drop(&mut self){unsafe{FindCloseChangeNotification(self.0);}}}
}
#[cfg(windows)]
fn run(folder:&str,stop:&AtomicBool,tx:&mpsc::Sender<Message>,ctx:&Context)->Result<(),String>{
    let path=Path::new(folder);
    if !path.is_absolute(){return Err("발주 이미지 수신 폴더는 절대 경로여야 합니다.".into());}
    let root=path.canonicalize().map_err(|_|"발주 이미지 수신 폴더를 찾을 수 없습니다.")?;
    if !root.is_dir(){return Err("발주 이미지 수신 폴더가 아닙니다.".into());}
    let change=native::Change::open(&root)?;
    let store=crate::preview_store::PreviewStore::initialize()?;
    let mut seen=HashMap::new();
    // Initial scan recovers unaccepted files from before restart. After that,
    // no directory enumeration occurs unless Windows signals a change or a
    // pending stability observation is due. The bounded wait only checks stop.
    let mut due=Some(Instant::now());
    while !stop.load(Ordering::Acquire){
        if due.is_some_and(|deadline|Instant::now()>=deadline){
            due=if scan(&root,&mut seen,|key|store.folder_image_accepted(key),stop,tx,ctx)?{
                Some(Instant::now()+Duration::from_millis(750))
            }else{None};
        }
        let timeout=due.map(|deadline|deadline.saturating_duration_since(Instant::now()).as_millis().clamp(1,250) as u32).unwrap_or(250);
        if change.wait(timeout)?{
            due=Some(Instant::now()+Duration::from_millis(750));
        }
    }
    Ok(())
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
    #[cfg(windows)]
    #[test]
    fn native_change_event_wakes_waiter_for_new_file(){
        let dir=std::env::temp_dir().join(format!("bando-watch-event-{}",uuid::Uuid::new_v4()));
        fs::create_dir(&dir).unwrap();
        let change=native::Change::open(&dir).unwrap();
        assert!(!change.wait(20).unwrap());
        fs::write(dir.join("new.png"),b"synthetic").unwrap();
        assert!(change.wait(3000).unwrap());
        drop(change);
        fs::remove_dir_all(dir).unwrap();
    }
}
