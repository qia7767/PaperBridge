//! Local GGUF image recognition. A separate process is owned by the OCR lifecycle.
use crate::system::DesktopCommandExt;
use base64::Engine;
use serde_json::{json,Value};
use std::{process::{Child,Command,Stdio},sync::{Arc,Mutex},time::Duration};
struct Server { child:Arc<Mutex<Child>>, port:u16, key:String, prepared:bool }
static SERVER:Mutex<Option<Server>>=Mutex::new(None);

pub fn release(config:&Value) {
    if let Ok(mut slot)=SERVER.try_lock() {
        if slot.as_ref().is_some_and(|s|!crate::model_lifecycle::owns("paddleocr",&s.child)) {*slot=None;}
        if slot.is_some() && crate::model_lifecycle::claim_automatic_release("paddleocr",config) {
            if let Some(server)=slot.take() {crate::model_lifecycle::stop(&server.child);}
        }
    }
}
fn args(selected:&Value,port:u16)->Vec<String> {
    let gpu=selected["paddleocr_vl_device"].as_str().unwrap_or("cpu")!="cpu";
    let mut args=["--host","127.0.0.1","--port",&port.to_string(),"--alias","paddleocr","-c","4096","-np","1","--no-webui","--no-slots","-ngl",if gpu{"99"}else{"0"}].map(str::to_owned).to_vec();
    if gpu {args.extend(["--device".into(),selected["paddleocr_vl_device"].as_str().unwrap().into()]);}
    else {args.push("--no-mmproj-offload".into());}
    let configured=selected["paddleocr_vl_cpu_threads"].as_u64().unwrap_or(0);
    let threads=if configured==0 {std::thread::available_parallelism().map(|n|(n.get()/2).clamp(1,4) as u64).unwrap_or(2)} else {configured};
    args.extend(["-t".into(),threads.to_string()]);
    args
}
fn warmup_image()->image::DynamicImage {
    let mut image=image::RgbImage::from_pixel(224,112,image::Rgb([255,255,255]));
    // A tiny, fixed "A" exercises the vision encoder as well as text decoding.
    // It is generated in memory and never enters user history or OCR results.
    for (y,row) in [14u8,17,17,31,17,17,17].iter().enumerate() {
        for x in 0..5 {if row&(1<<(4-x))!=0 {for dy in 0..4 {for dx in 0..4 {
            image.put_pixel(100+x*4+dx,40+y as u32*4+dy,image::Rgb([0,0,0]));
        }}}}
    }
    image::DynamicImage::ImageRgb8(image)
}
pub fn run(selected:&Value,image:Option<&str>,ticket:u64)->Result<Value,String> {
    let id=selected["paddleocr_vl_model_id"].as_str().ok_or("PaddleOCR-VL 模型无效")?;
    let model=crate::paddleocr_vl::model(id)?;
    if !crate::paddleocr_vl::model_ready(id) {return Err("请先安装所选 GGUF 模型及视觉组件".into());}
    let gpu=selected["paddleocr_vl_device"].as_str().unwrap_or("cpu")!="cpu";
    if !crate::hymt_models::engine_installed_for("paddleocr",gpu) {return Err("请先安装对应的 PaddleOCR GGUF 推理引擎".into());}
    let weight_bytes=model["size"].as_u64().unwrap_or(0)+crate::paddleocr_vl::catalog()["projector"]["size"].as_u64().unwrap_or(0);
    if !gpu && crate::hymt_models::physical_memory().is_some_and(|(_,available)|available<weight_bytes+768*1024*1024) {return Err("当前可用内存不足以在 CPU 加载所选模型，请选择 GPU 或更小的模型".into());}
    let folder=crate::hymt_models::engine_folder_for("paddleocr",gpu)?;
    let mut slot=SERVER.lock().map_err(|_|"模型运行时正在使用中")?;
    if slot.as_ref().is_some_and(|s|s.child.lock().ok().is_none_or(|mut c|c.try_wait().ok().flatten().is_some())) {*slot=None;}
    crate::model_lifecycle::loading("paddleocr",ticket)?;
    crate::model_lifecycle::set_profile("paddleocr",ticket,selected.clone())?;
    if slot.is_none() {
        let listener=std::net::TcpListener::bind("127.0.0.1:0").map_err(|e|e.to_string())?;
        let port=listener.local_addr().map_err(|e|e.to_string())?.port();drop(listener);
        let key=crate::system::random_token()?;
        let child=Command::new(folder.join(crate::system::executable("llama-server")))
            .arg("-m").arg(crate::paddleocr_vl::gguf_path(model["file"].as_str().unwrap())?)
            .arg("--mmproj").arg(crate::paddleocr_vl::gguf_path(crate::paddleocr_vl::catalog()["projector"]["file"].as_str().unwrap())?)
            .arg("--chat-template-file").arg(crate::paddleocr_vl::gguf_path(crate::paddleocr_vl::catalog()["template"]["file"].as_str().unwrap())?).arg("--jinja")
            .args(args(selected,port)).env("LLAMA_API_KEY",&key).current_dir(&folder).inference_background()
            .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map_err(|e|e.to_string())?;
        crate::system::track_child(&child)?;
        let child=crate::model_lifecycle::track("paddleocr",child,ticket)?;
        *slot=Some(Server{child,port,key,prepared:false});
    }
    let server=slot.as_mut().unwrap();
    let http=crate::providers::client(true)?;
    let base=format!("http://127.0.0.1:{}",server.port);
    let mut ready=server.prepared;
    for _ in 0..if ready {0} else {300} {
        if !crate::model_lifecycle::valid("paddleocr",ticket) {return Err("已取消加载".into());}
        if server.child.lock().map_err(|_|"模型进程锁定")?.try_wait().map_err(|e|e.to_string())?.is_some() {return Err("PaddleOCR GGUF 推理进程已退出，请检查模型与引擎".into());}
        if http.get(format!("{base}/health")).bearer_auth(&server.key).timeout(Duration::from_secs(1)).send().ok().is_some_and(|r|r.status().is_success()) {ready=true;break;}
        std::thread::sleep(Duration::from_millis(200));
    }
    if !ready {return Err("PaddleOCR 模型加载超时".into());}
    let warmup=image.is_none();
    if warmup&&server.prepared {return Ok(json!({"ok":true}));}
    // Bound image area before sending it to the local vision encoder.
    let mut picture=if let Some(path)=image {image::open(path).map_err(|e|e.to_string())?} else {warmup_image()};
    let area=picture.width() as f64 * picture.height() as f64;
    if area>401408.0 {
        let scale=(401408.0/area).sqrt();
        picture=picture.resize((picture.width() as f64*scale).max(1.0) as u32,(picture.height() as f64*scale).max(1.0) as u32,image::imageops::FilterType::Triangle);
    }
    let mut bytes=std::io::Cursor::new(Vec::new());
    picture.write_to(&mut bytes,image::ImageFormat::Png).map_err(|e|e.to_string())?;
    let data=base64::engine::general_purpose::STANDARD.encode(bytes.into_inner());
    let mut request=json!({"model":"paddleocr","messages":[{"role":"user","content":[{"type":"image_url","image_url":{"url":format!("data:image/png;base64,{data}")}},{"type":"text","text":"OCR:"}]}],"temperature":0,"max_tokens":if warmup {2}else{2048}});
    if warmup {request["cache_prompt"]=json!(false);}
    let response=crate::providers::response(http.post(format!("{base}/v1/chat/completions")).bearer_auth(&server.key).json(&request))?;
    if !crate::model_lifecycle::valid("paddleocr",ticket) {return Err("已取消加载".into());}
    let text=response["choices"][0]["message"]["content"].as_str().ok_or("PaddleOCR 返回格式无效")?;
    server.prepared=true;
    if warmup {return Ok(json!({"ok":true}));}
    Ok(json!({"text":text.trim(),"items":[]}))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cpu_and_gpu_use_separate_offload_arguments() {
        let cpu=args(&json!({"paddleocr_vl_device":"cpu","paddleocr_vl_cpu_threads":3}),12345);
        assert!(cpu.contains(&"--no-mmproj-offload".into()));assert!(!cpu.contains(&"--device".into()));
        let gpu=args(&json!({"paddleocr_vl_device":"Vulkan0"}),12345);
        assert!(gpu.contains(&"Vulkan0".into()));assert!(!gpu.contains(&"--no-mmproj-offload".into()));
        assert!(cpu.windows(2).any(|s|s==["--host","127.0.0.1"]));
        assert!(!cpu.contains(&"--no-warmup".into()));
        assert!(!gpu.contains(&"--no-warmup".into()));
    }
    #[test]
    fn preheat_uses_a_small_in_memory_image() {
        let image=warmup_image().to_rgb8();
        assert_eq!(image.dimensions(),(224,112));
        let ink=image.pixels().filter(|p|p.0==[0,0,0]).count();
        assert!(ink>0&&ink<224*112/10);
    }
}
